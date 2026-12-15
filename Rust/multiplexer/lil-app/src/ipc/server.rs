//! A single worker owns the socket and wakes the UI after queuing a command.
//! The UI never waits for a client.

use super::{
    COMMAND_LIMIT, IO_TIMEOUT, READ, RESPONSE_LIMIT, Wire, private_path, ready, retry, valid,
};
use std::fs::{self, Permissions};
use std::io::{self, ErrorKind};
use std::net::Shutdown;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const UI_TIMEOUT: Duration = Duration::from_secs(5);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::request;
    use std::io::{Read, Write};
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
