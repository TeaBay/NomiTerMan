use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Error, ErrorKind, Read, Write};
use std::num::NonZeroU16;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use vt100::{Color, Parser};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub(crate) struct Session {
    pub id: String,
    pub cwd: String,
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

impl Session {
    pub(crate) fn check_end(mut self, selected: &Session) -> io::Result<()> {
        if self.id != selected.id {
            return Err(ErrorKind::NotFound.into());
        }
        // Compare the same display metadata used by the list, not just a
        // terminal ID that can survive a change of program or directory.
        crate::agent::identify(&mut self);
        if &self != selected {
            return Err(ErrorKind::ResourceBusy.into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Screen {
    pub session: Session,
    pub rows: usize,
    pub cols: usize,
    pub lines: Vec<String>,
    pub ansi: Vec<String>,
    pub x: usize,
    pub y: usize,
    pub cursor: bool,
    pub history: usize,
    pub discarded: usize,
    pub bracketed_paste: bool,
    pub application_cursor: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Size {
    pub cols: u16,
    pub rows: u16,
}

const MAX_COLS: u16 = 320;

impl Size {
    fn bounded(self) -> libc::winsize {
        libc::winsize {
            ws_row: self.rows.clamp(8, 120),
            ws_col: self.cols.clamp(20, MAX_COLS),
            ws_xpixel: 0,
            ws_ypixel: 0,
        }
    }
}

// vt100 truncates cells instead of reflowing them. On a lossy resize, keep
// the PTY geometry and let the browser wrap or scroll the existing output.
fn fits(screen: &mut vt100::Screen, rows: u16, cols: u16) -> bool {
    let (height, width) = screen.size();
    let (height, width) = (height.get(), width.get());
    if screen.alternate_screen() {
        // Both buffers resize together, but the saved primary screen is hidden.
        return rows >= height && cols >= width;
    }
    let occupied = |screen: &vt100::Screen, row, from, to| {
        (from..to).any(|col| {
            screen
                .cell(row, col)
                .is_some_and(|cell| cell.has_contents() || cell.is_wide_continuation())
        })
    };
    let (y, x) = screen.cursor_position();
    if cols < width && (x >= cols || (0..height).any(|r| occupied(screen, r, cols, width))) {
        return false;
    }
    // Reducing height pushes lines above the cursor into scrollback, but
    // discards any excess below it, including status bars.
    if rows < height && (rows.max(y + 1)..height).any(|r| occupied(screen, r, 0, width)) {
        return false;
    }
    // Growing the viewport can bring back older lines written at a wider size.
    let mut pull = usize::from(rows.saturating_sub(height)).min(screen.scrollback_len());
    while pull > 0 {
        screen.set_scrollback(pull);
        let count = pull.min(usize::from(height)) as u16;
        let clipped = (0..count).any(|r| occupied(screen, r, cols, MAX_COLS));
        screen.set_scrollback(0);
        if clipped {
            return false;
        }
        pull -= usize::from(count);
    }
    true
}

pub(crate) struct Pty {
    session: Session,
    leader: u32,
    process: Process,
    exit_fd: Option<OwnedFd>,
    // The drain thread owns the master. Exit closes it even if callers retain the Pty.
    terminal: Weak<Terminal>,
}

struct Process {
    child: Child,
    reader: Option<(UnixStream, JoinHandle<()>)>,
}

impl Process {
    fn wait(&mut self) -> io::Result<()> {
        self.child.wait()?;
        if let Some((stop, reader)) = self.reader.take() {
            // A background descendant might still have the slave open.
            drop(stop);
            reader
                .join()
                .map_err(|_| Error::other("terminal reader failed"))?;
        }
        Ok(())
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // Also covers failure to start the reader after a successful exec.
        let _ = self.child.kill();
        let _ = self.wait();
    }
}

fn open(size: &libc::winsize) -> io::Result<(File, File)> {
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty initializes two distinct owned descriptors on success;
    // no name buffer is supplied, and the kernel supplies the initial termios.
    let (master, slave) = unsafe {
        if libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            size,
        ) == -1
        {
            return Err(Error::last_os_error());
        }
        (File::from_raw_fd(master), File::from_raw_fd(slave))
    };
    // SAFETY: both files remain open; the flags are integer fcntl arguments.
    unsafe {
        for file in [&master, &slave] {
            if libc::fcntl(file.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) == -1 {
                return Err(Error::last_os_error());
            }
        }
        if libc::fcntl(master.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) == -1 {
            return Err(Error::last_os_error());
        }
    }
    Ok((master, slave))
}

impl Pty {
    pub(crate) fn spawn(
        command: &[OsString],
        cwd: &Path,
        cols: u16,
        rows: u16,
        id: String,
        scrollback: usize,
    ) -> io::Result<Self> {
        let (program, args) = command.split_first().ok_or(ErrorKind::InvalidInput)?;
        let size = Size { cols, rows }.bounded();
        let (master, slave) = open(&size)?;
        let (stop, wake) = UnixStream::pair()?;
        let terminal = Arc::new(Terminal {
            master,
            parser: Mutex::new(Parser::new_with_callbacks(
                NonZeroU16::new(size.ws_row).unwrap(),
                NonZeroU16::new(size.ws_col).unwrap(),
                scrollback,
                Replies::default(),
            )),
        });
        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(cwd)
            .env("PWD", cwd)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .env_remove("TERM_PROGRAM")
            .env_remove("TERM_PROGRAM_VERSION")
            .env_remove("COLUMNS")
            .env_remove("LINES")
            .stdin(slave.try_clone()?)
            .stdout(slave.try_clone()?)
            .stderr(slave);
        // SAFETY: only async-signal-safe operations in the forked child. Command
        // has already installed the slave on fd 0. TIOCSCTTY makes our new
        // session's process group foreground, so the line discipline delivers ^C.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                    return Err(Error::last_os_error());
                }
                let mut mask = std::mem::zeroed();
                libc::sigemptyset(&mut mask);
                if libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) == -1 {
                    return Err(Error::last_os_error());
                }
                for signal in [
                    libc::SIGHUP,
                    libc::SIGINT,
                    libc::SIGQUIT,
                    libc::SIGTSTP,
                    libc::SIGTTIN,
                    libc::SIGTTOU,
                    libc::SIGCHLD,
                ] {
                    if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                        return Err(Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let mut process = Process {
            child: cmd.spawn()?,
            reader: None,
        };
        drop(cmd);
        let session = Session {
            id,
            cwd: cwd.to_string_lossy().into_owned(),
            summary: String::new(),
            title: Path::new(program)
                .file_name()
                .unwrap_or(program)
                .to_string_lossy()
                .into_owned(),
        };
        let live = Arc::downgrade(&terminal);
        let reader = thread::Builder::new().spawn(move || terminal.drain(wake))?;
        process.reader = Some((stop, reader));
        Ok(Self {
            session,
            leader: process.child.id(),
            exit_fd: {
                // SAFETY: our child has not been reaped. A successful syscall
                // returns a new fd used only for exit notification.
                let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, process.child.id(), 0) };
                (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as _) })
            },
            process,
            terminal: live,
        })
    }

    // One worker owns the Child for its entire life. Never signal a PID
    // supplied by the browser or have a second thread race wait() and kill().
    pub(crate) fn wait_for_request(&mut self, socket: BorrowedFd<'_>) -> io::Result<bool> {
        let exit = self.exit_fd.as_ref().map_or(-1, AsRawFd::as_raw_fd);
        let mut fds = [socket.as_raw_fd(), exit].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // On kernels without pidfd_open, periodically check the owned child.
        let timeout = if exit < 0 { 250 } else { -1 };
        loop {
            // SAFETY: both descriptors and the pollfd array outlive poll.
            if unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) } < 0 {
                let error = Error::last_os_error();
                if error.kind() == ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            if fds[1].revents != 0 || (exit < 0 && self.process.child.try_wait()?.is_some()) {
                self.process.wait()?;
                return Ok(false);
            }
            if fds[0].revents != 0 {
                return Ok(true);
            }
        }
    }

    pub(crate) fn end(&mut self) -> io::Result<()> {
        self.process.child.kill()?;
        self.process.wait()
    }

    fn live(&self) -> io::Result<(Arc<Terminal>, u32)> {
        let terminal = self.terminal.upgrade().ok_or(ErrorKind::NotFound)?;
        // SAFETY: the Arc keeps the master open through tcgetpgrp.
        let group = unsafe { libc::tcgetpgrp(terminal.master.as_raw_fd()) };
        if group <= 0 {
            return Err(ErrorKind::NotFound.into());
        }
        Ok((terminal, group as u32))
    }

    fn describe(&self, group: u32) -> Session {
        // A pipeline can outlive its group leader. Fall back to the session
        // leader, including any directory changes it made since launch.
        let cwd = fs::read_link(format!("/proc/{group}/cwd"))
            .or_else(|_| fs::read_link(format!("/proc/{}/cwd", self.leader)));
        let exe = (group != self.leader)
            .then(|| fs::read_link(format!("/proc/{group}/exe")).ok())
            .flatten();
        Session {
            id: self.session.id.clone(),
            cwd: cwd.map_or_else(
                |_| self.session.cwd.clone(),
                |p| p.to_string_lossy().into_owned(),
            ),
            title: crate::agent::foreground(
                group,
                exe.as_deref()
                    .and_then(Path::file_name)
                    .and_then(|name| name.to_str())
                    .unwrap_or(&self.session.title),
            ),
            summary: String::new(),
        }
    }

    pub(crate) fn session(&self) -> io::Result<Session> {
        let (terminal, group) = self.live()?;
        let mut session = self.describe(group);
        session.summary = terminal.parser.lock().unwrap().callbacks().title.clone();
        Ok(session)
    }

    pub(crate) fn screen(&self, history: usize, resize: Option<Size>) -> io::Result<Screen> {
        let (terminal, group) = self.live()?;
        let session = self.describe(group);
        let mut parser = terminal.parser.lock().unwrap();
        if let Some(size) = resize {
            let size = size.bounded();
            let rows = NonZeroU16::new(size.ws_row).unwrap();
            let cols = NonZeroU16::new(size.ws_col).unwrap();
            if parser.screen().size() != (rows, cols)
                && fits(parser.screen_mut(), rows.get(), cols.get())
            {
                // Hold the parser lock until both sides agree, before processing the redraw.
                // SAFETY: the master is live and the kernel reads a valid winsize.
                if unsafe { libc::ioctl(terminal.master.as_raw_fd(), libc::TIOCSWINSZ, &size) } < 0
                {
                    return Err(Error::last_os_error());
                }
                parser.set_size(rows, cols);
            }
        }
        let mut frame = capture(&mut parser, session, history);
        write!(frame.session.id, ":{group}").unwrap();
        Ok(frame)
    }

    pub(crate) fn input(&self, text: &str, foreground: u32) -> io::Result<()> {
        let terminal = self.terminal.upgrade().ok_or(ErrorKind::NotFound)?;
        let parser = terminal.parser.lock().unwrap();
        let (_, group) = self.live()?;
        if foreground != group
            || (text.starts_with("\x1b[200~") && !parser.screen().bracketed_paste())
            || !parser.callbacks().pending.is_empty()
        {
            return Err(ErrorKind::ResourceBusy.into());
        }
        terminal.write(text.as_bytes())
    }
}

struct Terminal {
    master: File,
    parser: Mutex<Parser<Replies>>,
}

impl Terminal {
    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        // Both writers hold the parser lock. Never replay a partially accepted paste.
        match (&self.master).write(bytes) {
            Ok(n) if n == bytes.len() => Ok(()),
            Ok(_) => Err(ErrorKind::WriteZero.into()),
            Err(e) if e.raw_os_error() == Some(libc::EIO) => Err(ErrorKind::NotFound.into()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Err(ErrorKind::ResourceBusy.into()),
            Err(e) => Err(e),
        }
    }

    fn drain(&self, wake: UnixStream) {
        let mut fds = [self.master.as_raw_fd(), wake.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let mut bytes = [0; 8192];
        loop {
            // SAFETY: both descriptors and all pollfd entries stay live for poll.
            if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, -1) } == -1 {
                if Error::last_os_error().kind() == ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            if fds[1].revents != 0 || fds[0].revents & (libc::POLLIN | libc::POLLOUT) == 0 {
                return;
            }
            let mut parser = self.parser.lock().unwrap();
            if fds[0].revents & libc::POLLIN != 0 {
                match (&self.master).read(&mut bytes) {
                    Ok(0) => return,
                    Ok(n) => parser.process(&bytes[..n]),
                    Err(e)
                        if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
                    Err(_) => return,
                }
            }
            let replies = &mut parser.callbacks_mut().pending;
            if !replies.is_empty() {
                match (&self.master).write(replies.as_bytes()) {
                    Ok(0) => return,
                    Ok(n) => {
                        replies.drain(..n);
                    }
                    Err(e)
                        if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
                    Err(_) => return,
                }
            }
            fds[0].events = if replies.is_empty() {
                libc::POLLIN
            } else {
                libc::POLLIN | libc::POLLOUT
            };
        }
    }
}

#[derive(Default)]
struct Replies {
    pending: String,
    title: String,
    discarded: usize,
}

impl vt100::Callbacks for Replies {
    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.title = crate::agent::summary(&String::from_utf8_lossy(title));
    }

    fn on_scroll(&mut self, _: vt100::capture::RowContents<'_>, alternate: bool) {
        if !alternate {
            self.discarded += 1;
        }
    }

    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        first: Option<u8>,
        second: Option<u8>,
        params: &[&[u16]],
        code: char,
    ) {
        if let (None | Some(b'?'), None, [[6]], 'n') = (first, second, params, code) {
            if self.pending.len() >= 65536 {
                return;
            }
            let (row, col) = cursor(screen);
            let prefix = if first.is_some() { "?" } else { "" };
            write!(self.pending, "\x1b[{prefix}{};{}R", row + 1, col + 1).unwrap();
        }
    }
}

fn cursor(screen: &vt100::Screen) -> (u16, u16) {
    let (row, col) = screen.cursor_position();
    // vt100 uses one past the last column to represent pending autowrap.
    (row, col.min(screen.size().1.get() - 1))
}

fn capture(parser: &mut Parser<Replies>, mut session: Session, requested: usize) -> Screen {
    session.summary = parser.callbacks().title.clone();
    let discarded = parser.callbacks().discarded;
    let screen = parser.screen_mut();
    let (rows, cols) = screen.size();
    let (rows, cols) = (rows.get(), cols.get());
    let history = screen.scrollback_len();
    let mut remaining = requested.min(history);
    let mut lines = Vec::with_capacity(remaining + usize::from(rows));
    while remaining > 0 {
        screen.set_scrollback(remaining);
        let count = remaining.min(usize::from(rows));
        lines.extend(screen.rows(0, MAX_COLS).take(count));
        remaining -= count;
    }
    screen.set_scrollback(0);
    lines.extend(screen.rows(0, cols));
    let ansi = (0..rows).map(|row| ansi_row(screen, row, cols)).collect();
    let (y, x) = cursor(screen);
    Screen {
        session,
        rows: rows.into(),
        cols: cols.into(),
        bracketed_paste: screen.bracketed_paste(),
        application_cursor: screen.application_cursor(),
        lines,
        ansi,
        x: x.into(),
        y: y.into(),
        cursor: !screen.hide_cursor(),
        history,
        discarded: if screen.alternate_screen() {
            0
        } else {
            discarded
        },
    }
}

// vt100's basic capture joins wrapped rows, and rows_formatted emits cursor
// movements. The browser needs physical rows and only SGR, never raw controls.
fn ansi_row(screen: &vt100::Screen, row: u16, cols: u16) -> String {
    let mut line = String::new();
    const PLAIN: (Color, Color, [bool; 5]) = (Color::Default, Color::Default, [false; 5]);
    let mut previous = PLAIN;
    let mut spaces = 0;
    for col in 0..cols {
        let cell = screen.cell(row, col).unwrap();
        if cell.is_wide_continuation() {
            continue;
        }
        let flags = [
            cell.bold(),
            cell.dim(),
            cell.italic(),
            cell.underline(),
            cell.inverse(),
        ];
        let style = (cell.fgcolor(), cell.bgcolor(), flags);
        if !cell.has_contents() && style == PLAIN {
            spaces += 1;
            continue;
        }
        if spaces != 0 {
            if previous != PLAIN {
                line.push_str("\x1b[0m");
                previous = PLAIN;
            }
            line.extend(std::iter::repeat_n(' ', spaces));
            spaces = 0;
        }
        if style != previous {
            line.push_str("\x1b[0");
            for (enabled, code) in flags.into_iter().zip([1, 2, 3, 4, 7]) {
                if enabled {
                    write!(line, ";{code}").unwrap();
                }
            }
            for (color, code) in [(style.0, 38), (style.1, 48)] {
                match color {
                    Color::Default => (),
                    Color::Idx(i) => write!(line, ";{code};5;{i}").unwrap(),
                    Color::Rgb(r, g, b) => write!(line, ";{code};2;{r};{g};{b}").unwrap(),
                }
            }
            line.push('m');
            previous = style;
        }
        line.push_str(if cell.has_contents() {
            cell.contents()
        } else {
            " "
        });
    }
    if previous != PLAIN {
        line.push_str("\x1b[0m");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(parser: &mut Parser<Replies>, history: usize) -> Screen {
        let session = Session {
            id: String::new(),
            cwd: String::new(),
            title: String::new(),
            summary: String::new(),
        };
        capture(parser, session, history)
    }

    #[test]
    fn narrow_view_keeps_wide_output_and_can_fit_after_clear() {
        let mut p = Parser::new(24.try_into().unwrap(), 129.try_into().unwrap(), 8);
        p.process(format!("{:094}TAIL99\r\n", 0).as_bytes());
        assert!(!fits(p.screen_mut(), 31, 39));
        p.process(b"\x1b[?1049h");
        assert!(!fits(p.screen_mut(), 31, 39));
        p.process(b"\x1b[?1049l\x1b[2J\x1b[H");
        assert!(fits(p.screen_mut(), 31, 39));
        p.process(format!("{}中", "x".repeat(38)).as_bytes());
        p.process(b"\r\n");
        assert!(!fits(p.screen_mut(), 31, 39));
    }

    #[test]
    fn history_tail_does_not_move_live_view() {
        let mut p = Parser::new_with_callbacks(
            2.try_into().unwrap(),
            8.try_into().unwrap(),
            4,
            Replies::default(),
        );
        p.process(b"a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng");
        let s = frame(&mut p, 3);
        assert_eq!(s.history, 4);
        assert_eq!(s.discarded, 1);
        assert_eq!(s.lines, ["c", "d", "e", "f", "g"]);
        assert_eq!(s.ansi, ["f", "g"]);
        p.process(b"!\x1b[?1049h\x1b[?25lX");
        let alt = frame(&mut p, 10_000);
        assert_eq!(alt.history, 0);
        assert!(!alt.cursor);
        assert_eq!(alt.lines, ["X", ""]);
        p.process(b"\x1b[?1049l");
        assert_eq!(frame(&mut p, 0).lines, ["f", "g!"]);
    }

    #[test]
    fn sgr_preserves_columns_and_wraps_without_osc() {
        let mut p = Parser::new_with_callbacks(
            2.try_into().unwrap(),
            4.try_into().unwrap(),
            0,
            Replies::default(),
        );
        p.process("\x1b]2;hidden\x07\x1b[2C\x1b[31m中X\x1b[m!".as_bytes());
        let s = frame(&mut p, 0);
        assert_eq!(s.session.summary, "hidden");
        assert_eq!(s.lines, ["  中", "X!"]);
        let mut painted = Parser::default();
        for line in &s.ansi {
            for escape in line.split('\x1b').skip(1) {
                let (sgr, _) = escape.strip_prefix('[').unwrap().split_once('m').unwrap();
                assert!(sgr.bytes().all(|c| c.is_ascii_digit() || c == b';'));
            }
            painted.process(line.as_bytes());
            painted.process(b"\r\n");
        }
        assert_eq!(painted.screen().contents(), "  中\nX!");
        assert_eq!(
            painted.screen().cell(0, 2).unwrap().fgcolor(),
            Color::Idx(1)
        );
        assert_eq!(
            painted.screen().cell(1, 0).unwrap().fgcolor(),
            Color::Idx(1)
        );
        assert_eq!(
            painted.screen().cell(1, 1).unwrap().fgcolor(),
            Color::Default
        );
        assert_eq!((s.x, s.y), (2, 1));
    }

    #[test]
    fn cursor_query_reports_position_at_query_not_end_of_read() {
        let mut p = Parser::new_with_callbacks(
            2.try_into().unwrap(),
            4.try_into().unwrap(),
            0,
            Replies::default(),
        );
        p.process(b"abcd\x1b[");
        p.process(b"6nX\x1b[?6n");
        assert_eq!(p.callbacks().pending, "\x1b[1;4R\x1b[?2;2R");
    }
}
