use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{self, Command, ExitStatus, Stdio};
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
        let mut dir = std::env::temp_dir().join(format!("lil-mail-{}-{ticket}", process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        // Never reuse or remove a directory left by a previous process.
        let mut suffix = 0;
        while let Err(error) = builder.create(&dir) {
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
            suffix += 1;
            dir.set_extension(suffix.to_string());
        }
        let program = Self(dir);
        let sources = [
            ("filter.rs", source.as_str()),
            ("worker.rs", include_str!("worker.rs")),
            ("messages.rs", include_str!("messages.rs")),
        ];
        for (name, contents) in sources {
            fs::write(program.0.join(name), contents)?;
        }
        let (stderr, diagnostics) = program.capture()?;
        let status = run(
            Command::new("rustc")
                .args(["--edition=2024", "--error-format=short"])
                .arg(program.0.join("worker.rs"))
                .arg("-o")
                .arg(program.0.join("worker"))
                .stdout(Stdio::null())
                .stderr(stderr),
            Duration::from_secs(30),
            "build",
        )?;
        if !status.success() {
            let mut message = Vec::new();
            diagnostics.take(16 * 1024).read_to_end(&mut message)?;
            return Err(io::Error::other(format!(
                "build failed\n{}",
                String::from_utf8_lossy(&message)
            )));
        }
        for (name, _) in sources {
            fs::remove_file(program.0.join(name))?;
        }
        Ok(program)
    }

    pub(super) fn preview(&self) -> io::Result<Vec<u8>> {
        let (stdout, output) = self.capture()?;
        let status = run(
            Command::new(self.0.join("worker"))
                .current_dir(&self.0)
                .stdout(stdout),
            Duration::from_secs(3),
            "filter",
        )?;
        if !status.success() {
            return Err(io::Error::other(format!("filter failed ({status})")));
        }
        let mut reply = Vec::new();
        output.take(6).read_to_end(&mut reply)?;
        match reply.as_slice() {
            [0, ids @ ..] if super::valid(ids) => Ok(ids.to_vec()),
            _ => Err(io::Error::other("invalid filter reply")),
        }
    }

    // A regular file reaches EOF even if a descendant still holds the writer.
    // Unlink it immediately. The reader has its own cursor starting at byte zero.
    fn capture(&self) -> io::Result<(File, File)> {
        let path = self.0.join("output");
        let writer = File::create_new(&path)?;
        let reader = File::open(&path)?;
        fs::remove_file(path)?;
        Ok((writer, reader))
    }
}

fn run(command: &mut Command, limit: Duration, name: &str) -> io::Result<ExitStatus> {
    let mut child = command.stdin(Stdio::null()).spawn()?;
    let deadline = Instant::now() + limit;
    let error = loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Err(error) => break error,
            Ok(None) if Instant::now() >= deadline => {
                break io::Error::new(io::ErrorKind::TimedOut, format!("{name} timed out"));
            }
            Ok(None) => thread::sleep(Duration::from_millis(5)),
        }
    };
    let _ = child.kill();
    child.wait()?;
    Err(error)
}

#[test]
fn a_stalled_candidate_is_reaped_and_its_directory_is_removed() -> io::Result<()> {
    let program = Program::compile(
        6004,
        "pub fn matches(_: bool, _: &str) -> bool { loop { std::thread::park() } }".into(),
    )?;
    let dir = program.0.clone();
    assert_eq!(fs::read_dir(&dir)?.count(), 1);
    let error = run(
        &mut Command::new(dir.join("worker")),
        Duration::from_millis(30),
        "filter",
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    drop(program);
    assert!(!dir.exists());
    Ok(())
}
