use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{self, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(super) struct Program(PathBuf);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Program {
    pub(super) fn compile(ticket: u64, source: String) -> io::Result<Self> {
        let dir = std::env::temp_dir().join(format!("lil-mail-{}-{ticket}", process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        let program = Self(dir);
        fs::write(program.0.join("filter.rs"), source)?;
        fs::write(program.0.join("worker.rs"), include_str!("worker.rs"))?;
        fs::write(program.0.join("messages.rs"), include_str!("messages.rs"))?;
        let build = Command::new("rustc")
            .args(["--edition=2024", "--error-format=short"])
            .arg(program.0.join("worker.rs"))
            .arg("-o")
            .arg(program.0.join("worker"))
            .stdin(Stdio::null())
            .output()?;
        if !build.status.success() {
            return Err(io::Error::other(format!(
                "build failed\n{}",
                String::from_utf8_lossy(&build.stderr)
            )));
        }
        Ok(program)
    }

    pub(super) fn preview(&self) -> io::Result<Vec<u8>> {
        let mut child = Command::new(self.0.join("worker"))
            .current_dir(&self.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                child.wait()?;
                return Err(io::Error::new(io::ErrorKind::TimedOut, "filter timed out"));
            }
            thread::sleep(Duration::from_millis(5));
        };
        let mut reply = Vec::new();
        child
            .stdout
            .take()
            .unwrap()
            .take(6)
            .read_to_end(&mut reply)?;
        if !status.success() {
            return Err(io::Error::other(format!("filter failed ({status})")));
        }
        match reply.as_slice() {
            [0, ids @ ..] if super::valid(ids) => Ok(ids.to_vec()),
            _ => Err(io::Error::other("invalid filter reply")),
        }
    }
}
