//! One command and one JSON line per local connection.

#[cfg(any(target_os = "macos", test))]
mod server;
#[cfg(target_os = "macos")]
pub use server::Server;

use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::COMMAND_LIMIT;

const RESPONSE_LIMIT: u64 = 8 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(1);
const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);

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
