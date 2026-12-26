use crate::native::now_ms;
use crate::pty::{Screen, Session};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) fn list() -> io::Result<Vec<Session>> {
    Server::local()?.list()
}

pub(crate) fn screen(id: &str, history: usize, scrollback: usize) -> io::Result<Screen> {
    Server::local()?.screen(id, history.min(scrollback), scrollback)
}

pub(crate) fn input(id: &str, text: &str, expires: u128) -> io::Result<()> {
    Server::local()?.input(id, text, expires)
}

pub(crate) fn end(selected: &Session, expires: u128) -> io::Result<()> {
    Server::local()?.end(selected, expires)
}

// Strip record separators in tmux, before splitting the records. Never expand
// a pane's command, path or title as another format. The default title is host.
const META: &str = concat!(
    "#{pane_id}:#{pid}:#{start_time}:#{pane_pid}:#{pane_dead}\t",
    "#{s/[\x01-\x1f\x7f]/ /:pane_current_command}\t",
    "#{s/[\x01-\x1f\x7f]/ /:pane_current_path}\t",
    "#{?#{==:#{pane_title},#{host}},,#{s/[\x01-\x1f\x7f]/ /:pane_title}}"
);
const METRICS: &str = concat!(
    "#{pane_height} #{pane_width} #{cursor_x} #{cursor_y} #{cursor_flag} ",
    "#{history_size} #{alternate_on} #{keypad_cursor_flag} #{?bracketed_paste_flag,1,0}"
);
const TIMEOUT: Duration = Duration::from_secs(2);

struct Server(PathBuf);

impl Server {
    fn local() -> io::Result<Self> {
        let base = std::env::var_os("TMUX_TMPDIR")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        Self::at(base)
    }

    fn at(base: PathBuf) -> io::Result<Self> {
        // SAFETY: geteuid takes no arguments and has no preconditions.
        let uid = unsafe { libc::geteuid() };
        let dir = base.join(format!("tmux-{uid}"));
        let meta = fs::symlink_metadata(&dir)?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let path = dir.join("default");
        let meta = fs::symlink_metadata(&path)?;
        if !meta.file_type().is_socket() || meta.uid() != uid {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(Self(path))
    }

    fn run(&self, args: &[&str], script: &[u8]) -> io::Result<String> {
        // A private socket can carry the whole bounded script before spawn. No
        // command text in argv, files, shell strings, or tmux paste buffers.
        let (mut channel, client) = UnixStream::pair()?;
        channel.set_nonblocking(true)?;
        channel.write_all(script)?;
        channel.shutdown(Shutdown::Write)?;
        channel.set_nonblocking(false)?;
        let deadline = Instant::now() + TIMEOUT;
        let mut child = Command::new("tmux")
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .args(["-N", "-u", "-S"])
            .arg(&self.0)
            .args(args)
            .stdin(Stdio::from(OwnedFd::from(client.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(client)))
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| ErrorKind::Other)?;
        let result = (|| -> io::Result<_> {
            let mut out = Vec::new();
            let mut buf = [0; 16384];
            loop {
                let remaining = deadline
                    .checked_duration_since(Instant::now())
                    .ok_or(ErrorKind::TimedOut)?;
                channel.set_read_timeout(Some(remaining))?;
                let n = channel.read(&mut buf).map_err(|e| match e.kind() {
                    ErrorKind::WouldBlock => io::Error::from(ErrorKind::TimedOut),
                    _ => e,
                })?;
                if n == 0 {
                    break;
                }
                if out.len() + n > 16 * 1024 * 1024 {
                    return Err(ErrorKind::InvalidData.into());
                }
                out.extend_from_slice(&buf[..n]);
            }
            while child.try_wait()?.is_none() {
                if Instant::now() >= deadline {
                    return Err(ErrorKind::TimedOut.into());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(out)
        })();
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child.wait()?;
        let bytes = result?;
        if !status.success() {
            return Err(ErrorKind::Other.into());
        }
        Ok(String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }

    fn list(&self) -> io::Result<Vec<Session>> {
        let output = self.run(&["list-panes", "-aF", META], &[])?;
        let mut seen = HashSet::new();
        let mut sessions = Vec::new();
        for row in output.lines() {
            // Linked windows occur once per session in list-panes -a.
            if !seen.insert(row.split_once(':').ok_or(ErrorKind::InvalidData)?.0) {
                continue;
            }
            match Pane::parse(row) {
                Ok(pane) => sessions.push(pane.session),
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(sessions)
    }

    fn screen(&self, id: &str, history: usize, scrollback: usize) -> io::Result<Screen> {
        let target = target(id)?;
        // One command queue: both captures see the same geometry. No -J:
        // physical rows, including wrapped rows, are the browser's unit.
        let capture =
            format!("capture-pane -pt {target} -S -{history} ; capture-pane -pet {target}");
        let output = self.run(
            &[
                "display-message",
                "-pt",
                &target,
                &format!("{META}\t{METRICS}"),
                ";",
                "if-shell",
                "-Ft",
                &target,
                "#{pane_id}",
                &capture,
            ],
            &[],
        )?;
        let (header, body) = output.split_once('\n').ok_or(ErrorKind::InvalidData)?;
        let (meta, metrics) = header.rsplit_once('\t').ok_or(ErrorKind::InvalidData)?;
        let pane = Pane::parse(meta)?;
        if pane.session.id != id {
            return Err(ErrorKind::NotFound.into());
        }
        let mut metrics = metrics.split_ascii_whitespace();
        let mut number = || {
            metrics
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .ok_or(ErrorKind::InvalidData)
        };
        let (rows, cols, x, y) = (number()?, number()?, number()?, number()?);
        let cursor = number()? != 0;
        let retained = number()?;
        let available = if number()? == 0 { retained } else { 0 };
        let application_cursor = number()? != 0;
        // Most tmux releases do not expose this flag. Never infer it from
        // the program name: a false positive can submit a multi-line paste.
        let bracketed_paste = number()? != 0;
        if rows == 0 || cols == 0 || y >= rows {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut records = body.lines().rev();
        let mut ansi: Vec<_> = records.by_ref().take(rows).collect();
        let count = rows + available.min(history);
        let mut lines: Vec<_> = records.take(count).map(str::to_owned).collect();
        if ansi.len() != rows || lines.len() != count {
            return Err(ErrorKind::InvalidData.into());
        }
        lines.reverse();
        ansi.reverse();
        let ansi = ansi
            .into_iter()
            .zip(&lines[count - rows..])
            .map(|(styled, plain)| colors(styled, plain))
            .collect();
        let token = pane.foreground();
        let mut session = pane.session;
        if let Some(token) = token {
            session.id.push_str(&token);
        }
        Ok(Screen {
            session,
            rows,
            cols,
            lines,
            ansi,
            x: x.min(cols - 1),
            y,
            cursor,
            history: available.min(scrollback),
            discarded: available.saturating_sub(scrollback),
            application_cursor,
            bracketed_paste,
        })
    }

    fn end(&self, selected: &Session, expires: u128) -> io::Result<()> {
        let target = target(&selected.id)?;
        let output = self.run(&["display-message", "-pt", &target, META], &[])?;
        let row = output.trim_end_matches('\n');
        Pane::parse(row)?.session.check_end(selected)?;
        // Compare the complete row again in tmux's queue. A pane can keep
        // its PID while the shell changes folder or starts another job.
        let expected = format_literal(row);
        let deadline = command_deadline(expires)?;
        let script = format!(
            "if-shell -Ft {target} '#{{&&:#{{e|<:#{{T:#{{l:%s}}}},{deadline}}},#{{==:{META},{expected}}}}}' {{ \
             kill-pane -t {target} ; display-message -p ended }} {{ display-message -p changed }}\n",
        );
        match self.run(&["source-file", "-"], script.as_bytes())?.trim() {
            "ended" => Ok(()),
            "changed" if now_ms() / 1000 >= deadline => Err(ErrorKind::TimedOut.into()),
            "changed" => Err(ErrorKind::ResourceBusy.into()),
            _ => Err(ErrorKind::Other.into()),
        }
    }

    fn input(&self, id: &str, text: &str, expires: u128) -> io::Result<()> {
        if now_ms() >= expires {
            return Err(ErrorKind::TimedOut.into());
        }
        let target = target(id)?;
        let output = self.run(&["display-message", "-pt", &target, META], &[])?;
        let pane = Pane::parse(output.trim_end_matches('\n'))?;
        let suffix = id
            .strip_prefix(&pane.session.id)
            .filter(|s| s.is_empty() || s.starts_with('-'))
            .ok_or(ErrorKind::NotFound)?;
        if pane.foreground().as_deref() != Some(suffix) {
            return Err(ErrorKind::ResourceBusy.into());
        }
        // Repeat identity and input guards inside tmux's command queue.
        let command = format_literal(pane.command);
        let deadline = command_deadline(expires)?;
        let mut script = format!(
            "if-shell -Ft {target} '#{{==:#{{pane_id}}:#{{pid}}:#{{start_time}}:#{{pane_pid}}:#{{pane_dead}},{key}}}' {{ \
             if-shell -Ft {target} '#{{&&:#{{==:#{{pane_current_command}}:#{{pane_synchronized}}:#{{pane_input_off}}:#{{pane_in_mode}},{command}:0:0:0}},#{{e|<:#{{T:#{{l:%s}}}},{deadline}}}}}' {{ \
             send-keys -Ht {target}", key = pane.key,
        );
        script.reserve(text.len() * 3 + 100);
        for byte in text.bytes() {
            write!(script, " {byte:02x}").unwrap();
        }
        script.push_str(" ; display-message -p sent } { display-message -p busy } } { display-message -p gone }\n");
        match self.run(&["source-file", "-"], script.as_bytes())?.trim() {
            "sent" => Ok(()),
            "gone" => Err(ErrorKind::NotFound.into()),
            "busy" if now_ms() / 1000 >= deadline => Err(ErrorKind::TimedOut.into()),
            "busy" => Err(ErrorKind::ResourceBusy.into()),
            _ => Err(ErrorKind::Other.into()),
        }
    }
}

// Inside a single-quoted tmux format argument, keep metadata out of both
// the command parser and the format grammar. Preserve UTF-8 and field tabs.
fn format_literal(text: &str) -> String {
    let mut literal = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\'' | '\\' | '#' | ',' | '{' | '}' => write!(literal, "#{{a:{}}}", ch as u32).unwrap(),
            _ => literal.push(ch),
        }
    }
    literal
}

fn command_deadline(expires: u128) -> io::Result<u128> {
    // tmux's clock only has whole seconds. Round down so a stopped server
    // cannot replay expired actions when it resumes.
    let now = now_ms();
    let deadline = expires.min(now + TIMEOUT.as_millis()) / 1000;
    if now / 1000 >= deadline {
        return Err(ErrorKind::TimedOut.into());
    }
    Ok(deadline)
}

fn target(id: &str) -> io::Result<String> {
    let n = id
        .strip_prefix("tmux-")
        .and_then(|s| s.split_once('-'))
        .and_then(|(n, _)| n.parse::<u32>().ok())
        .ok_or(ErrorKind::NotFound)?;
    Ok(format!("%{n}"))
}

struct Pane<'a> {
    key: &'a str,
    command: &'a str,
    session: Session,
    group: u64,
    pid: u64,
    born: u64,
}

impl<'a> Pane<'a> {
    fn parse(row: &'a str) -> io::Result<Self> {
        let mut fields = row.split('\t');
        let key = fields.next().ok_or(ErrorKind::InvalidData)?;
        let mut parts = key.strip_prefix('%').ok_or(ErrorKind::NotFound)?.split(':');
        let mut number = || {
            parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or(ErrorKind::InvalidData)
        };
        let (pane, server, start, pid) = (number()?, number()?, number()?, number()?);
        if number()? != 0 || parts.next().is_some() {
            return Err(ErrorKind::NotFound.into());
        }
        let command = fields.next().ok_or(ErrorKind::InvalidData)?;
        let cwd = fields.next().ok_or(ErrorKind::InvalidData)?;
        let title = fields.next().ok_or(ErrorKind::InvalidData)?;
        let (group, born) = process(pid)?;
        let session = Session {
            id: format!("tmux-{pane}-{server}-{start}-{pid}-{born}"),
            cwd: cwd.to_owned(),
            title: command
                .split_ascii_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned(),
            summary: crate::agent::summary(title),
        };
        Ok(Self {
            key,
            command,
            session,
            group,
            pid,
            born,
        })
    }

    // A shell may still be alive after the program on screen has exited.
    // Bind input to *this viewer's* frame, not the last poll by any tab.
    fn foreground(&self) -> Option<String> {
        let started = if self.group == self.pid {
            self.born
        } else {
            process(self.group).ok()?.1
        };
        let mut hash = DefaultHasher::new();
        self.command.hash(&mut hash);
        Some(format!("-{}-{started}-{:x}", self.group, hash.finish()))
    }
}

// Linux /proc/<pid>/stat fields 8 (foreground process group) and 22 (birth
// tick). The parenthesized comm can itself contain spaces and parentheses.
fn process(pid: u64) -> io::Result<(u64, u64)> {
    let stat = fs::read(format!("/proc/{pid}/stat"))?;
    let tail = stat
        .rsplit(|b| *b == b')')
        .next()
        .ok_or(ErrorKind::InvalidData)?;
    let mut fields = std::str::from_utf8(tail)
        .map_err(|_| ErrorKind::InvalidData)?
        .split_ascii_whitespace();
    let group = fields.nth(5).and_then(|s| s.parse().ok()).unwrap_or(0);
    let born = fields
        .nth(13)
        .and_then(|s| s.parse().ok())
        .ok_or(ErrorKind::InvalidData)?;
    Ok((group, born))
}

// capture-pane -e can also include OSC 8 URLs and character set switches.
// Keep only SGR; use the paired plain row for unrecognized controls.
fn colors(mut row: &str, plain: &str) -> String {
    let mut line = String::with_capacity(row.len());
    while let Some((text, escape)) = row.split_once('\x1b') {
        line.push_str(text);
        if let Some((_, rest)) = escape
            .strip_prefix(']')
            .and_then(|s| s.split_once("\x1b\\"))
        {
            row = rest;
        } else if let Some((params, rest)) = escape
            .strip_prefix('[')
            .and_then(|s| s.split_once('m'))
            .filter(|(s, _)| {
                s.bytes()
                    .all(|b| b.is_ascii_digit() || b == b';' || b == b':')
            })
        {
            write!(line, "\x1b[{params}m").unwrap();
            row = rest;
        } else {
            return plain.to_owned();
        }
    }
    line.push_str(row);
    line.retain(|c| !c.is_control() || c == '\x1b');
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    struct Sandbox(PathBuf);

    impl Drop for Sandbox {
        fn drop(&mut self) {
            if let Ok(server) = Server::at(self.0.clone()) {
                let _ = server.run(&["kill-server"], &[]);
            }
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn frame(server: &Server, id: &str, ready: impl Fn(&Screen) -> bool) -> Screen {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let screen = server.screen(id, 2, 2).unwrap();
            if ready(&screen) {
                return screen;
            }
            assert!(
                Instant::now() < deadline,
                "synthetic pane did not become ready"
            );
        }
    }

    #[test]
    fn isolated_pane_follows_output_but_not_stale_input() {
        if Command::new("tmux")
            .arg("-V")
            .output()
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        {
            return;
        }
        let path =
            std::env::temp_dir().join(format!("nomi-test-{}-{}", std::process::id(), now_ms()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let sandbox = Sandbox(path);
        let status = Command::new("tmux")
            .env_clear()
            .env("HOME", &sandbox.0)
            .env("TMUX_TMPDIR", &sandbox.0)
            .env("SHELL", "/bin/sh")
            .env("LC_ALL", "C.UTF-8")
            .current_dir(&sandbox.0)
            .args([
                "-f",
                "/dev/null",
                "-L",
                "default",
                "new-session",
                "-ds",
                "test",
                "-x",
                "42",
                "-y",
                "6",
                "exec /bin/sh -i",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let server = Server::at(sandbox.0.clone()).unwrap();
        server
            .run(&["new-session", "-ds", "linked", "-t", "test"], &[])
            .unwrap();
        let sessions = server.list().unwrap();
        assert_eq!(sessions.len(), 1);
        let id = &sessions[0].id;
        let shell = frame(&server, id, |s| s.session.title == "sh");
        let send = |id: &str, text: &str| server.input(id, text, now_ms() + 5000);
        assert_eq!(send(id, "x").unwrap_err().kind(), ErrorKind::ResourceBusy);
        send(
            &shell.session.id,
            "printf '1\\n2\\n3\\n4\\n5\\n6\\n7\\n8\\n\\033[?1h\\033[31mred\\033[0m'; exec cat\r",
        )
        .unwrap();
        let cat = frame(&server, id, |s| s.session.title == "cat");
        assert_eq!((cat.rows, cat.cols, cat.history), (6, 42, 2));
        assert!(cat.discarded > 0 && cat.application_cursor);
        assert_eq!(cat.lines.last().unwrap(), "red");
        assert!(cat.ansi.last().unwrap().contains("\x1b[31mred"));
        assert_eq!(
            send(&shell.session.id, "x").unwrap_err().kind(),
            ErrorKind::ResourceBusy
        );
        assert_eq!(
            server.input(&cat.session.id, "x", 0).unwrap_err().kind(),
            ErrorKind::TimedOut
        );
        server
            .run(
                &["set-window-option", "-t", "%0", "synchronize-panes", "on"],
                &[],
            )
            .unwrap();
        assert_eq!(
            send(&cat.session.id, "x").unwrap_err().kind(),
            ErrorKind::ResourceBusy
        );
        server
            .run(
                &["set-window-option", "-t", "%0", "synchronize-panes", "off"],
                &[],
            )
            .unwrap();
        send(&cat.session.id, "文;#{pid}").unwrap();
        frame(&server, id, |s| s.lines.last().unwrap() == "red文;#{pid}");
        assert!(server.run(&["list-buffers"], &[]).unwrap().is_empty());
        server
            .run(&["respawn-pane", "-kt", "%0", "exec cat"], &[])
            .unwrap();
        assert_eq!(
            server.screen(id, 0, 0).unwrap_err().kind(),
            ErrorKind::NotFound
        );
        assert_eq!(
            send(&cat.session.id, "x").unwrap_err().kind(),
            ErrorKind::NotFound
        );
        assert_eq!(
            server
                .end(&sessions[0], now_ms() + 5000)
                .unwrap_err()
                .kind(),
            ErrorKind::NotFound
        );
        let mut current = server.list().unwrap().pop().unwrap();
        frame(&server, &current.id, |s| s.session.title == "cat");
        server
            .run(
                &[
                    "select-pane",
                    "-t",
                    "%0",
                    "-T",
                    "文稿, 'draft' #{pane_id} \\ notes",
                ],
                &[],
            )
            .unwrap();
        current = server.list().unwrap().pop().unwrap();
        crate::agent::identify(&mut current);
        let mut stale = current.clone();
        stale.cwd.push_str("/old");
        assert_eq!(
            server.end(&stale, now_ms() + 5000).unwrap_err().kind(),
            ErrorKind::ResourceBusy
        );
        assert_eq!(
            server.end(&current, 0).unwrap_err().kind(),
            ErrorKind::TimedOut
        );
        server
            .run(&["split-window", "-dt", "%0", "exec cat"], &[])
            .unwrap();
        let sibling = server
            .list()
            .unwrap()
            .into_iter()
            .find(|s| s.id != current.id)
            .unwrap();
        server.end(&current, now_ms() + 5000).unwrap();
        let remaining = server.list().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, sibling.id);
    }

    #[test]
    fn keeps_color_without_exposing_hyperlink_targets() {
        let line = "\x1b]8;;private\x1b\\link\x1b[32m\x1b]8;;\x1b\\green\x1b[39m";
        assert_eq!(colors(line, "linkgreen"), "link\x1b[32mgreen\x1b[39m");
    }
}
