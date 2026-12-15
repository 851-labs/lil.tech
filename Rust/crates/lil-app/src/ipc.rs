//! One command and one JSON line per local connection. A single worker owns all socket I/O.
//! It wakes the UI only after queuing a command. The UI never waits for a client.

use std::fs::{self, Permissions};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const COMMAND_LIMIT: u64 = 8 * 1024;
const RESPONSE_LIMIT: u64 = 8 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(1);
const UI_TIMEOUT: Duration = Duration::from_secs(5);
const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);
const INVALID: &str = r#"{"ok":false,"error":"invalid or incomplete command"}"#;
const EXPIRED: &str = r#"{"ok":false,"error":"request timed out"}"#;
const BAD_RESPONSE: &str = r#"{"ok":false,"error":"invalid or oversized response"}"#;

struct Command {
    line: String,
    expires: Instant,
    reply: Sender<String>,
}

pub struct Server {
    commands: Option<Receiver<Command>>,
    stop: UnixStream,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    pub fn listen(path: &Path, wake: fn()) -> io::Result<Self> {
        let path = private_path(path)?;
        let listener = UnixListener::bind(&path)?;
        let socket = SocketFile(path.clone(), fs::symlink_metadata(&path)?);
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let (stop, cancel) = UnixStream::pair()?;
        let (send, commands) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("lil-ipc".into())
            .spawn(move || {
                let _socket = socket;
                while ready(&listener, READ, Some(&cancel), None).is_ok() {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = serve(stream, &cancel, &send, wake);
                        }
                        Err(e) if retry(&e) => continue,
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            commands: Some(commands),
            stop,
            worker: Some(worker),
        })
    }

    /// Run on the UI thread in response to `wake`. Skip requests that timed out in the queue.
    pub fn drain(&self, mut handle: impl FnMut(&str) -> String) -> usize {
        let mut count = 0;
        for command in self.commands.as_ref().unwrap().try_iter() {
            if Instant::now() < command.expires {
                let _ = command.reply.send(handle(&command.line));
                count += 1;
            }
        }
        count
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Dropping queued replies releases recv_timeout. The control socket interrupts poll
        // even if a client stalled or somebody removed the listening socket's name.
        drop(self.commands.take());
        let _ = self.stop.shutdown(Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn serve(
    stream: UnixStream,
    cancel: &UnixStream,
    send: &Sender<Command>,
    wake: fn(),
) -> io::Result<()> {
    let mut wire = Wire::new(stream, Some(cancel))?;
    let Ok(line) = wire.read_line(COMMAND_LIMIT, IO_TIMEOUT) else {
        return wire.write_line(INVALID);
    };
    let (reply, result) = mpsc::channel();
    let expires = Instant::now() + UI_TIMEOUT;
    let command = Command {
        line,
        expires,
        reply,
    };
    send.send(command)
        .map_err(|_| ErrorKind::ConnectionAborted)?;
    wake();
    let response = result
        .recv_timeout(UI_TIMEOUT)
        .unwrap_or_else(|_| EXPIRED.into());
    let line = if valid(&response, RESPONSE_LIMIT) {
        &response
    } else {
        BAD_RESPONSE
    };
    wire.write_line(line)
}

fn valid(line: &str, limit: u64) -> bool {
    !line.is_empty() && line.len() as u64 <= limit && !line.contains(['\n', '\r'])
}

pub fn request(path: &Path, line: &str) -> io::Result<String> {
    if !valid(line, COMMAND_LIMIT) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let path = private_path(path)?;
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.file_type().is_socket() || metadata.uid() != uid() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "expected your Unix socket",
        ));
    }
    let mut wire = Wire::new(UnixStream::connect(path)?, None)?;
    wire.write_line(line)?;
    wire.read_line(RESPONSE_LIMIT, CLIENT_TIMEOUT)
}

// The enclosing directory controls who can reach a Unix socket, including on systems that
// ignore the socket's own permission bits. Resolve it once for bind and eventual cleanup.
fn private_path(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    let dir = path
        .parent()
        .ok_or(ErrorKind::InvalidInput)?
        .canonicalize()?;
    let metadata = dir.metadata()?;
    if !metadata.is_dir() || metadata.uid() != uid() || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "use a socket inside a private directory you own (mode 0700)",
        ));
    }
    Ok(dir.join(name))
}

struct SocketFile(PathBuf, fs::Metadata);

impl Drop for SocketFile {
    fn drop(&mut self) {
        if let Ok(current) = fs::symlink_metadata(&self.0)
            && current.file_type().is_socket()
            && (current.dev(), current.ino()) == (self.1.dev(), self.1.ino())
        {
            let _ = fs::remove_file(&self.0);
        }
    }
}

// One absolute deadline per line, so a client trickling bytes cannot monopolize the worker.
struct Wire<'a> {
    stream: UnixStream,
    cancel: Option<&'a UnixStream>,
    deadline: Instant,
}

impl<'a> Wire<'a> {
    fn new(stream: UnixStream, cancel: Option<&'a UnixStream>) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            cancel,
            deadline: Instant::now(),
        })
    }

    fn write_line(&mut self, line: &str) -> io::Result<()> {
        self.deadline = Instant::now() + IO_TIMEOUT;
        writeln!(self, "{line}")
    }

    fn read_line(&mut self, limit: u64, timeout: Duration) -> io::Result<String> {
        self.deadline = Instant::now() + timeout;
        let mut line = String::new();
        BufReader::new(self.take(limit + 1)).read_line(&mut line)?;
        if line.pop() != Some('\n') || !valid(&line, limit) {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(line)
    }

    fn transfer(
        &mut self,
        events: i16,
        mut op: impl FnMut(&mut UnixStream) -> io::Result<usize>,
    ) -> io::Result<usize> {
        loop {
            ready(&self.stream, events, self.cancel, Some(self.deadline))?;
            match op(&mut self.stream) {
                Err(e) if retry(&e) => continue,
                result => return result,
            }
        }
    }
}

fn retry(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock)
}

impl Read for Wire<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.transfer(READ, |stream| stream.read(buf))
    }
}

impl Write for Wire<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.transfer(WRITE, |stream| stream.write(buf))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// std has no portable way to wait for either socket readiness or a shutdown signal.
const READ: i16 = 1;
const WRITE: i16 = 4;

#[repr(C)]
struct PollFd {
    fd: RawFd,
    events: i16,
    revents: i16,
}

#[cfg(target_os = "linux")]
type Nfds = std::ffi::c_ulong;
#[cfg(not(target_os = "linux"))]
type Nfds = std::ffi::c_uint;

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: Nfds, timeout_ms: i32) -> i32;
    fn geteuid() -> u32;
}

fn uid() -> u32 {
    // SAFETY: POSIX geteuid takes no arguments and has no caller preconditions.
    unsafe { geteuid() }
}

fn ready(
    socket: &impl AsRawFd,
    events: i16,
    cancel: Option<&UnixStream>,
    deadline: Option<Instant>,
) -> io::Result<()> {
    let stop = cancel.map_or(-1, AsRawFd::as_raw_fd);
    let mut fds = [(socket.as_raw_fd(), events), (stop, READ)].map(|(fd, events)| PollFd {
        fd,
        events,
        revents: 0,
    });
    loop {
        let timeout = deadline.map_or(-1, |end| {
            end.saturating_duration_since(Instant::now()).as_millis() as i32
        });
        if timeout == 0 {
            return Err(ErrorKind::TimedOut.into());
        }
        // SAFETY: both initialized entries stay live and exclusively borrowed for this call.
        match unsafe { poll(fds.as_mut_ptr(), 2, timeout) } {
            -1 => {
                let e = io::Error::last_os_error();
                if e.kind() != ErrorKind::Interrupted {
                    return Err(e);
                }
            }
            0 => return Err(ErrorKind::TimedOut.into()),
            _ if fds[1].revents != 0 => return Err(ErrorKind::ConnectionAborted.into()),
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("lil-{}-{id}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            Self(dir.join("socket"))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(self.0.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn wake_then_handle_on_ui_and_reply_once() {
        static WAKE: OnceLock<Sender<()>> = OnceLock::new();
        let (tx, rx) = mpsc::channel();
        WAKE.set(tx).unwrap();
        let path = Fixture::new();
        let server = Server::listen(&path.0, || WAKE.get().unwrap().send(()).unwrap()).unwrap();
        assert_eq!(server.drain(|_| unreachable!()), 0);
        assert_eq!(path.0.metadata().unwrap().mode() & 0o777, 0o600);
        thread::scope(|scope| {
            let response = format!(r#"{{"text":"{}"}}"#, "à".repeat(100_000));
            for (command, answer, expected) in [
                ("split down", r#"{"ok":true}"#, r#"{"ok":true}"#),
                ("state", response.as_str(), response.as_str()),
                ("bad", "1\n2", BAD_RESPONSE),
            ] {
                let socket = &path.0;
                let client = scope.spawn(move || request(socket, command).unwrap());
                rx.recv_timeout(UI_TIMEOUT).unwrap();
                assert_eq!(
                    server.drain(|line| {
                        assert_eq!(line, command);
                        answer.to_owned()
                    }),
                    1
                );
                assert_eq!(client.join().unwrap(), expected);
            }
        });
        drop(server);
        assert!(!path.0.exists());
    }

    #[test]
    fn reject_shared_directories_links_and_collisions() {
        let path = Fixture::new();
        let dir = path.0.parent().unwrap();
        fs::set_permissions(dir, Permissions::from_mode(0o755)).unwrap();
        assert!(Server::listen(&path.0, || {}).is_err());
        assert_eq!(
            request(&path.0, "read").unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        fs::set_permissions(dir, Permissions::from_mode(0o700)).unwrap();
        let server = Server::listen(&path.0, || {}).unwrap();
        assert!(Server::listen(&path.0, || {}).is_err());
        let link = dir.join("link");
        symlink(&path.0, &link).unwrap();
        assert!(request(&link, "read").is_err());
        fs::remove_file(&path.0).unwrap();
        fs::write(&path.0, "replacement").unwrap();
        drop(server);
        assert_eq!(fs::read_to_string(&path.0).unwrap(), "replacement");
    }

    #[test]
    fn malformed_or_partial_lines_never_reach_the_ui() {
        let path = Fixture::new();
        let server = Server::listen(&path.0, || {}).unwrap();
        assert!(request(&path.0, "split\nquit").is_err());
        let oversized = vec![b'x'; COMMAND_LIMIT as usize + 1];
        for bytes in [b"\xff\n".as_slice(), b"partial", b"\n", &oversized] {
            let mut client = UnixStream::connect(&path.0).unwrap();
            client.set_read_timeout(Some(UI_TIMEOUT)).unwrap();
            client.write_all(bytes).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            let mut answer = String::new();
            client.read_to_string(&mut answer).unwrap();
            assert_eq!(answer, format!("{INVALID}\n"));
        }
        assert_eq!(server.drain(|_| unreachable!()), 0);
    }

    #[test]
    fn incomplete_command_times_out_and_drop_interrupts_another_client() {
        let path = Fixture::new();
        let server = Server::listen(&path.0, || {}).unwrap();
        let mut stalled = UnixStream::connect(&path.0).unwrap();
        stalled.set_read_timeout(Some(UI_TIMEOUT)).unwrap();
        stalled.write_all(b"incomplete").unwrap();
        let mut answer = String::new();
        stalled.read_to_string(&mut answer).unwrap();
        assert_eq!(answer, format!("{INVALID}\n"));
        let _another = UnixStream::connect(&path.0).unwrap();
        let now = Instant::now();
        drop(server);
        assert!(now.elapsed() < IO_TIMEOUT);
    }

    #[test]
    fn drop_cancels_a_request_waiting_for_the_ui() {
        static WAKE: OnceLock<Sender<()>> = OnceLock::new();
        let (tx, rx) = mpsc::channel();
        WAKE.set(tx).unwrap();
        let path = Fixture::new();
        let server = Server::listen(&path.0, || WAKE.get().unwrap().send(()).unwrap()).unwrap();
        let mut client = UnixStream::connect(&path.0).unwrap();
        client.write_all(b"state\n").unwrap();
        rx.recv_timeout(UI_TIMEOUT).unwrap();
        let now = Instant::now();
        drop(server);
        assert!(now.elapsed() < IO_TIMEOUT);
    }
}
