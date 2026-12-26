use crate::config::MAX_SCROLLBACK;
use crate::pty::{Pty, Screen, Session, Size};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    borrow::Cow,
    ffi::OsString,
    fs::{self, File},
    io::{self, Error, ErrorKind, Read, Write},
    mem::{self, size_of},
    net::Shutdown,
    os::{
        fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
        unix::{
            ffi::OsStrExt,
            fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(crate) struct Native {
    dir: File,
    command: Vec<OsString>,
    scrollback: usize,
}

pub(crate) fn uid() -> libc::uid_t {
    // SAFETY: geteuid takes no arguments and cannot fail.
    unsafe { libc::geteuid() }
}

fn private(meta: &fs::Metadata) -> bool {
    meta.is_dir() && meta.uid() == uid() && meta.mode() & 0o777 == 0o700
}

pub(crate) fn private_dir(path: &Path) -> io::Result<File> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let dir = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)?;
    if !private(&dir.metadata()?) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

// Pin the checked directory and keep even long XDG paths out of sockaddr_un.
pub(crate) fn dir_path(dir: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

pub(crate) fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn fresh(expires: u128) -> io::Result<()> {
    if now_ms() > expires {
        return Err(ErrorKind::TimedOut.into());
    }
    Ok(())
}

impl Native {
    pub(crate) fn new(
        command: Vec<OsString>,
        namespace: &str,
        scrollback: usize,
    ) -> io::Result<Self> {
        if command.is_empty()
            || namespace.is_empty()
            || !namespace
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && fs::symlink_metadata(p).is_ok_and(|m| private(&m)))
            .map(|p| p.join("nomi"))
            .unwrap_or_else(|| PathBuf::from(format!("/tmp/nomi-{}", uid())));
        let root = private_dir(&base)?;
        let dir = private_dir(&dir_path(&root).join(namespace))?;
        Ok(Self {
            dir,
            command,
            scrollback,
        })
    }

    pub(crate) fn create(
        &self,
        cwd: &Path,
        cols: u16,
        rows: u16,
        expires: u128,
        task: Option<(&std::ffi::OsStr, &str)>,
    ) -> io::Result<String> {
        fresh(expires)?;
        let (parent, worker) = UnixStream::pair()?;
        // Only this private socket carries the launch settings. The worker inherits
        // the namespace as its cwd; the job itself gets the requested absolute cwd.
        let mut child = Command::new("/proc/self/exe")
            .arg("--pty-worker")
            .current_dir(dir_path(&self.dir))
            .stdin(Stdio::from(OwnedFd::from(worker)))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        thread::Builder::new().spawn(move || {
            let _ = child.wait();
        })?;
        let mut channel = Channel::new(parent, Instant::now() + Duration::from_secs(5))?;
        channel.send(&(
            &self.command,
            cwd.as_os_str(),
            cols,
            rows,
            self.scrollback,
            expires,
            task,
        ))?;
        channel.response(64 << 10)
    }

    pub(crate) fn list(&self) -> io::Result<(Vec<Session>, bool)> {
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut entries = fs::read_dir(dir_path(&self.dir))?.fuse();
        let mut sessions = Vec::new();
        let mut incomplete = false;
        let mut pending = Vec::new();
        loop {
            // Send a bounded batch before waiting for any reply. No per-socket
            // threads, and no unlink on refusal: only the owner removes a socket.
            while pending.len() < 32 {
                if Instant::now() >= deadline {
                    return Ok((sessions, true));
                }
                let Some(entry) = entries.next() else { break };
                let Ok(entry) = entry else {
                    incomplete = true;
                    continue;
                };
                let Ok(mut id) = entry.file_name().into_string() else {
                    continue;
                };
                let Some(stem) = id.strip_suffix(".sock") else {
                    continue;
                };
                id.truncate(stem.len());
                match self.begin(&id, Request::Session, deadline) {
                    Ok(channel) => pending.push((id, channel)),
                    Err(e) => incomplete |= e.kind() != ErrorKind::NotFound,
                }
            }
            if pending.is_empty() {
                return Ok((sessions, incomplete));
            }
            let wait_until = deadline.min(Instant::now() + Duration::from_millis(100));
            for (id, channel) in pending.drain(..) {
                match channel.session_reply(wait_until) {
                    Ok(session) if session.id == id => sessions.push(session),
                    Ok(_) => incomplete = true,
                    Err(e) => incomplete |= e.kind() != ErrorKind::NotFound,
                }
            }
        }
    }

    pub(crate) fn screen(
        &self,
        id: &str,
        history: usize,
        resize: Option<Size>,
        expires: u128,
    ) -> io::Result<Screen> {
        self.request(
            id,
            Request::Screen {
                history,
                resize,
                expires,
            },
        )
    }

    pub(crate) fn input(&self, id: &str, text: &str, expires: u128) -> io::Result<()> {
        fresh(expires)?;
        let (id, foreground) = id.split_once(':').ok_or(ErrorKind::NotFound)?;
        self.request(
            id,
            Request::Input {
                text: Cow::Borrowed(text),
                foreground: foreground.parse().map_err(|_| ErrorKind::InvalidInput)?,
                expires,
            },
        )
    }

    pub(crate) fn end(&self, selected: &Session, expires: u128) -> io::Result<()> {
        fresh(expires)?;
        self.request(
            &selected.id,
            Request::End {
                selected: Cow::Borrowed(selected),
                expires,
            },
        )
    }

    fn request<T: DeserializeOwned>(&self, id: &str, request: Request<'_>) -> io::Result<T> {
        self.begin(id, request, Instant::now() + Duration::from_secs(3))
            .and_then(|channel| channel.response(64 << 20))
            .map_err(|e| match e.kind() {
                ErrorKind::WouldBlock => ErrorKind::TimedOut.into(),
                _ => e,
            })
    }

    fn begin(&self, id: &str, request: Request<'_>, deadline: Instant) -> io::Result<Channel> {
        if !valid_id(id) {
            return Err(ErrorKind::NotFound.into());
        }
        let path = dir_path(&self.dir).join(format!("{id}.sock"));
        let meta = fs::symlink_metadata(&path)?;
        if !meta.file_type().is_socket() || meta.uid() != uid() {
            return Err(ErrorKind::NotFound.into());
        }
        // A refusal at connect means a stale name. After connecting, an
        // interrupted reply says nothing about whether the terminal is alive.
        let stream = connect(&path).map_err(|e| match e.kind() {
            ErrorKind::ConnectionRefused => ErrorKind::NotFound.into(),
            _ => e,
        })?;
        let mut channel = Channel::new(stream, deadline)?;
        channel.send(&(id, request))?;
        Ok(channel)
    }
}

#[derive(Serialize, Deserialize)]
enum Request<'a> {
    Session,
    End {
        selected: Cow<'a, Session>,
        expires: u128,
    },
    Screen {
        history: usize,
        resize: Option<Size>,
        expires: u128,
    },
    Input {
        text: Cow<'a, str>,
        foreground: u32,
        expires: u128,
    },
}

// A blocking UnixStream::connect can hang indefinitely on a full accept queue.
// Linux AF_UNIX returns EAGAIN instead with SOCK_NONBLOCK; don't retry delivery.
fn connect(path: &Path) -> io::Result<UnixStream> {
    // SAFETY: sockaddr_un consists entirely of integers. The zeroed tail
    // terminates the pathname and we check its size before copying.
    let mut addr: libc::sockaddr_un = unsafe { mem::zeroed() };
    addr.sun_family = libc::AF_UNIX as _;
    let bytes = path.as_os_str().as_bytes();
    if bytes.len() >= addr.sun_path.len() {
        return Err(ErrorKind::InvalidInput.into());
    }
    for (dst, src) in addr.sun_path.iter_mut().zip(bytes) {
        *dst = *src as _;
    }
    // SAFETY: socket returns a new descriptor on success. Transfer ownership
    // exactly once, before the fallible connect with a live sockaddr_un.
    let stream = unsafe {
        let fd = libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        );
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        let stream = UnixStream::from_raw_fd(fd);
        if libc::connect(
            fd,
            (&raw const addr).cast(),
            size_of::<libc::sockaddr_un>() as _,
        ) < 0
        {
            return Err(Error::last_os_error());
        }
        stream
    };
    stream.set_nonblocking(false)?;
    Ok(stream)
}

// One request and one response per connection. Half-close marks the end of
// each JSON message. A slow peer cannot extend the deadline with partial I/O.
struct Channel {
    stream: UnixStream,
    deadline: Instant,
}

impl Channel {
    fn new(stream: UnixStream, deadline: Instant) -> io::Result<Self> {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: both output pointers are live and len is the buffer size.
        if unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut cred).cast(),
                &mut len,
            )
        } < 0
        {
            return Err(Error::last_os_error());
        }
        if len as usize != size_of::<libc::ucred>() || cred.uid != uid() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(Self { stream, deadline })
    }

    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| ErrorKind::TimedOut.into())
    }

    // Shutdown::Write ends a valid request (POLLRDHUP). A full hangup means
    // the caller left while queued, so don't inject its input into the job.
    fn check_sender(&self) -> io::Result<()> {
        let mut fd = libc::pollfd {
            fd: self.stream.as_raw_fd(),
            events: 0,
            revents: 0,
        };
        // SAFETY: fd is a single live pollfd and the stream still owns its fd.
        if unsafe { libc::poll(&mut fd, 1, 0) } < 0 {
            return Err(Error::last_os_error());
        }
        if fd.revents != 0 {
            return Err(ErrorKind::BrokenPipe.into());
        }
        Ok(())
    }

    fn receive<T: DeserializeOwned>(&mut self, limit: u64) -> io::Result<T> {
        let mut bytes = Vec::new();
        self.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(ErrorKind::InvalidData.into());
        }
        serde_json::from_slice(&bytes).map_err(Into::into)
    }

    fn send(&mut self, message: &impl Serialize) -> io::Result<()> {
        let bytes = serde_json::to_vec(message)?;
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            self.stream.set_write_timeout(Some(self.remaining()?))?;
            let written = self.stream.write(rest)?;
            if written == 0 {
                return Err(ErrorKind::WriteZero.into());
            }
            rest = &rest[written..];
        }
        self.stream.shutdown(Shutdown::Write)
    }

    fn session_reply(mut self, wait_until: Instant) -> io::Result<Session> {
        if Instant::now() < wait_until {
            self.deadline = wait_until;
        } else {
            // An earlier worker exhausted the batch wait. Drain replies that
            // are already queued without giving each straggler another timeout.
            self.stream.set_nonblocking(true)?;
        }
        self.response(64 << 10)
    }

    fn response<T: DeserializeOwned>(mut self, limit: u64) -> io::Result<T> {
        self.receive::<Result<T, i32>>(limit)?
            .map_err(Error::from_raw_os_error)
    }

    fn reply<T: Serialize>(&mut self, result: io::Result<T>) -> io::Result<()> {
        self.send(&result.map_err(|e| {
            e.raw_os_error().unwrap_or(match e.kind() {
                ErrorKind::NotFound => libc::ENOENT,
                ErrorKind::TimedOut => libc::ETIMEDOUT,
                ErrorKind::InvalidInput => libc::EINVAL,
                ErrorKind::PermissionDenied => libc::EACCES,
                ErrorKind::WouldBlock => libc::EAGAIN,
                ErrorKind::ResourceBusy => libc::EBUSY,
                _ => libc::EIO,
            })
        }))
    }
}

impl Read for Channel {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        self.stream.read(buf).map_err(|e| match e.kind() {
            ErrorKind::WouldBlock => ErrorKind::TimedOut.into(),
            _ => e,
        })
    }
}

fn serve(stream: UnixStream, id: &str, pty: &Pty) -> io::Result<Option<Channel>> {
    let mut channel = Channel::new(stream, Instant::now() + Duration::from_secs(2))?;
    let (target, request): (String, Request<'static>) = channel.receive(65536)?;
    if target != id {
        channel.reply::<()>(Err(ErrorKind::NotFound.into()))?;
        return Ok(None);
    }
    match request {
        Request::Session => channel.reply(pty.session()),
        Request::End { selected, expires } => {
            let checked = pty
                .session()
                .and_then(|current| current.check_end(&selected))
                .and_then(|_| channel.check_sender())
                .and_then(|_| fresh(expires));
            match checked {
                Ok(()) => return Ok(Some(channel)),
                Err(error) => channel.reply::<()>(Err(error)),
            }
        }
        Request::Screen {
            history,
            resize,
            expires,
        } => {
            if resize.is_some() {
                channel.check_sender()?;
                fresh(expires)?;
            }
            channel.reply(pty.screen(history.min(MAX_SCROLLBACK), resize))
        }
        Request::Input {
            text,
            foreground,
            expires,
        } => {
            let result = if text.is_empty() || text.len() > 8192 {
                Err(ErrorKind::InvalidInput.into())
            } else {
                channel
                    .check_sender()
                    .and_then(|_| fresh(expires))
                    .and_then(|_| pty.input(&text, foreground))
            };
            channel.reply(result)
        }
    }?;
    Ok(None)
}

pub(crate) fn worker() -> io::Result<()> {
    let socket = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    let mut parent = Channel::new(socket, Instant::now() + Duration::from_secs(5))?;
    // SAFETY: setsid has no arguments. Detach before starting the terminal.
    if unsafe { libc::setsid() } < 0 {
        return Err(Error::last_os_error());
    }
    if !private(&fs::metadata(".")?) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let (mut command, cwd, cols, rows, scrollback, expires, task) = parent.receive::<(
        Vec<OsString>,
        OsString,
        u16,
        u16,
        usize,
        u128,
        Option<(OsString, String)>,
    )>(8 << 20)?;
    if command.is_empty() || !Path::new(&cwd).is_absolute() || scrollback > MAX_SCROLLBACK {
        return Err(ErrorKind::InvalidInput.into());
    }
    let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    let id = uuid.trim().to_owned();
    let path = format!("{id}.sock");
    let listener = UnixListener::bind(&path)?;
    let bound = fs::symlink_metadata(&path)?;
    let mut prompt = None;
    let mut ending = None;
    let result = (|| {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        let start = fresh(expires).and_then(|_| {
            if let Some((agent, task)) = task {
                // Give a fresh agent a private @file, never task text in argv or a shell.
                let file = std::env::current_dir()?.join(format!("{id}.md"));
                let mut out = File::options()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&file)?;
                let mut arg = OsString::from("@");
                arg.push(&file);
                prompt = Some(file);
                out.write_all(task.as_bytes())?;
                command.clear();
                command.push(agent);
                if Path::new(&command[0])
                    .file_name()
                    .is_some_and(|name| name == "omp")
                {
                    command.push(format!("--session-id={id}").into());
                }
                command.push(arg);
            }
            Pty::spawn(
                &command,
                Path::new(&cwd),
                cols,
                rows,
                id.clone(),
                scrollback,
            )
        });
        drop(command);
        let mut pty = match start {
            Ok(pty) => pty,
            Err(e) => return parent.reply::<String>(Err(e)),
        };
        // The launcher can disappear after spawn. Its connection never owns the job.
        let _ = parent.reply(Ok(&id));
        drop(parent);
        while pty.wait_for_request(listener.as_fd())? {
            let Ok((stream, _)) = listener.accept() else {
                continue;
            };
            if let Ok(Some(channel)) = serve(stream, &id, &pty) {
                ending = Some(channel);
                return pty.end();
            }
        }
        Ok(())
    })();
    if let Some(file) = prompt {
        let _ = fs::remove_file(file);
    }
    if fs::symlink_metadata(&path).is_ok_and(|m| m.dev() == bound.dev() && m.ino() == bound.ino()) {
        fs::remove_file(path)?;
    }
    // Only acknowledge after the child, PTY reader and session socket are gone.
    if let Some(mut channel) = ending {
        return channel.reply(result);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "00000000-0000-4000-8000-000000000001";

    fn isolated(run: impl FnOnce(&Native, &Path)) {
        let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap();
        let path = std::env::temp_dir().join(format!("nomi-test-{}", uuid.trim()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let native = Native {
            dir: File::open(&path).unwrap(),
            command: vec!["sh".into()],
            scrollback: 100,
        };
        run(&native, &dir_path(&native.dir));
        fs::remove_dir_all(path).unwrap();
    }

    fn accept(listener: &UnixListener) -> Channel {
        let (stream, _) = listener.accept().unwrap();
        let mut channel = Channel::new(stream, Instant::now() + Duration::from_secs(1)).unwrap();
        let (id, _): (String, Request<'static>) = channel.receive(65536).unwrap();
        assert_eq!(id, ID);
        channel
    }

    #[test]
    fn discovery_keeps_healthy_sessions_and_never_unlinks_stale_sockets() {
        isolated(|native, dir| {
            let stale = dir.join("00000000-0000-4000-8000-000000000002.sock");
            drop(UnixListener::bind(&stale).unwrap());
            let (sessions, incomplete) = native.list().unwrap();
            assert!(sessions.is_empty() && !incomplete);

            let _stuck =
                UnixListener::bind(dir.join("00000000-0000-4000-8000-000000000003.sock")).unwrap();
            let listener = UnixListener::bind(dir.join(format!("{ID}.sock"))).unwrap();
            let peer = thread::spawn(move || {
                accept(&listener)
                    .reply(Ok(Session {
                        id: ID.into(),
                        cwd: "/".into(),
                        title: "sh".into(),
                        summary: String::new(),
                    }))
                    .unwrap();
            });
            let (sessions, incomplete) = native.list().unwrap();
            assert!(incomplete);
            assert!(matches!(sessions.as_slice(), [session] if session.id == ID));
            assert!(stale.exists());
            peer.join().unwrap();
        });
    }

    #[test]
    fn interrupted_input_is_not_gone_and_busy_survives_ipc() {
        isolated(|native, dir| {
            let listener = UnixListener::bind(dir.join(format!("{ID}.sock"))).unwrap();
            let peer = thread::spawn(move || {
                drop(accept(&listener));
                accept(&listener)
                    .reply::<()>(Err(ErrorKind::ResourceBusy.into()))
                    .unwrap();
            });
            let frame_id = format!("{ID}:42");
            let input = || native.input(&frame_id, "x", u128::MAX).unwrap_err();
            assert!(matches!(
                input().kind(),
                ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::BrokenPipe
            ));
            let busy = input();
            assert_eq!(busy.kind(), ErrorKind::ResourceBusy);
            assert_eq!(busy.raw_os_error(), Some(libc::EBUSY));
            peer.join().unwrap();
            // A finished worker unlinks its socket, unlike an interrupted reply.
            fs::remove_file(dir.join(format!("{ID}.sock"))).unwrap();
            assert_eq!(input().kind(), ErrorKind::NotFound);
        });
    }
}
