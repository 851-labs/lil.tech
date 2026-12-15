//! Run the same multiplexer in a window, on standard input or as a replay.

#[cfg(any(target_os = "macos", test))]
mod commands;
#[cfg(any(target_os = "macos", test))]
mod demo;
#[cfg(target_os = "macos")]
mod host;
#[cfg(unix)]
mod ipc;
#[cfg(all(target_os = "macos", feature = "mail-demo"))]
mod mail;
mod mcp;
#[cfg(any(target_os = "macos", test))]
mod menu;
#[cfg(any(target_os = "macos", test))]
mod offscreen;
#[cfg(any(target_os = "macos", test))]
mod palette;
#[cfg(any(target_os = "macos", test))]
mod scene;
#[cfg(any(target_os = "macos", test))]
mod theme;
#[cfg(any(target_os = "macos", test))]
mod view;
mod viewport;
#[cfg(any(target_os = "macos", test))]
mod workspace_palette;

use std::process::ExitCode;

const COMMAND_LIMIT: u64 = 8 * 1024;

#[cfg(all(target_os = "macos", feature = "mail-demo"))]
const USAGE: &str = "lil [--demo | --mail | --mail-filter PATH] [--palette] [--smoke MS] [--listen PATH]
lil --socket PATH COMMAND
lil --mcp PATH [--mail]
lil --render [demo|tabs|hold|palette|mail] [--scale 1|2]
lil --headless

--mail opens a sample inbox. --mail-filter runs trusted local Rust on every save without a sandbox.";

#[cfg(all(target_os = "macos", not(feature = "mail-demo")))]
const USAGE: &str = "lil [--demo] [--palette] [--smoke MS] [--listen PATH]
lil --socket PATH COMMAND
lil --mcp PATH
lil --render [demo|tabs|hold|palette] [--scale 1|2]
lil --headless";

#[cfg(all(unix, not(target_os = "macos")))]
const USAGE: &str = "lil --headless\nlil --socket PATH COMMAND";
#[cfg(not(unix))]
const USAGE: &str = "lil --headless";

fn path_arg(value: &str) -> Result<&std::path::Path, String> {
    if value.is_empty() || value.starts_with('-') {
        return Err(USAGE.into());
    }
    Ok(std::path::Path::new(value))
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let args = args
        .iter()
        .map(|arg| arg.to_str().ok_or("expected UTF-8 arguments"))
        .collect::<Result<Vec<_>, _>>()?;
    match args.as_slice() {
        ["--help" | "-h"] => {
            use lil_session::catalog::{Argument, OPERATIONS};
            println!("{USAGE}\n\nWorkspace commands");
            for op in OPERATIONS {
                let arg = match op.argument() {
                    Argument::None => String::new(),
                    Argument::Id => " <id>".into(),
                    Argument::Direction(choices) => format!(" {}", choices.join("|")),
                };
                println!("  {}{}    {}", op.verb, arg, op.description);
            }
            #[cfg(all(target_os = "macos", feature = "mail-demo"))]
            {
                println!("\nMail commands in a running inbox");
                for op in mail::OPERATIONS {
                    let arg = if op.takes_id() { " <id>" } else { "" };
                    println!("  {}{}    {}", op.verb(), arg, op.description());
                }
            }
        }
        ["--mcp", path] => mcp::serve(path_arg(path)?, false).map_err(|e| e.to_string())?,
        #[cfg(all(target_os = "macos", feature = "mail-demo"))]
        ["--mcp", path, "--mail"] => {
            mcp::serve(path_arg(path)?, true).map_err(|e| e.to_string())?
        }
        #[cfg(unix)]
        ["--socket", path, command @ ..] if !command.is_empty() => {
            let reply = ipc::request(path_arg(path)?, &command.join(" "))
                .map_err(|e| format!("{path} — {e}"))?;
            println!("{reply}");
            if !mcp::reply_ok(&reply) {
                return Ok(ExitCode::FAILURE);
            }
        }
        ["--headless"] => headless(std::io::stdin().lock(), std::io::stdout().lock())
            .map_err(|e| e.to_string())?,
        _ => native(&args)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn headless(
    mut input: impl std::io::BufRead,
    mut output: impl std::io::Write,
) -> std::io::Result<()> {
    use lil_session::{Session, control};
    use std::io::{BufRead, Read};
    let mut session = Session::default();
    let (bar, content) = viewport::bounds(1040., 680.);
    session.set_bounds(bar, content);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        // Allow CRLF. Discard the entire remainder of an oversized command before
        // reading again, so a suffix cannot be interpreted as the next command.
        let mut line = input.by_ref().take(COMMAND_LIMIT + 2);
        if line.read_until(b'\n', &mut bytes)? == 0 {
            break;
        }
        if line.limit() == 0 && !bytes.ends_with(b"\n") {
            input.skip_until(b'\n')?;
            bytes.clear();
        }
        let command = std::str::from_utf8(&bytes)
            .ok()
            .filter(|s| s.trim_end_matches(['\r', '\n']).len() as u64 <= COMMAND_LIMIT)
            .unwrap_or("");
        let reply = control::execute(&mut session, std::time::Duration::ZERO, command);
        session.finish_animations();
        writeln!(output, "{reply}")?;
        output.flush()?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn native(args: &[&str]) -> Result<(), String> {
    use lil_macos::Renderer;
    use std::io::{self, Write};
    let usage = USAGE;
    let mut args = args.iter().copied().peekable();
    if args.next_if_eq(&"--render").is_none() {
        let mut demo = false;
        let mut palette = false;
        let mut smoke = None;
        let mut listen = None;
        #[cfg(feature = "mail-demo")]
        let mut mail = None;
        while let Some(arg) = args.next() {
            match arg {
                "--demo" if !demo => demo = true,
                #[cfg(feature = "mail-demo")]
                "--mail" if mail.is_none() => mail = Some(host::Inbox::Sample),
                #[cfg(feature = "mail-demo")]
                "--mail-filter" if mail.is_none() => {
                    let source = path_arg(args.next().ok_or(usage)?)?;
                    if source.extension().is_none_or(|ext| ext != "rs")
                        || !source.symlink_metadata().is_ok_and(|meta| meta.is_file())
                    {
                        return Err("--mail-filter requires a regular, trusted .rs file".into());
                    }
                    mail = Some(host::Inbox::Filter(source));
                }
                "--palette" if !palette => palette = true,
                "--smoke" if smoke.is_none() => {
                    smoke = Some(args.next().and_then(|s| s.parse().ok()).ok_or(usage)?)
                }
                "--listen" if listen.is_none() => {
                    listen = Some(path_arg(args.next().ok_or(usage)?)?)
                }
                _ => return Err(usage.into()),
            }
        }
        #[cfg(feature = "mail-demo")]
        if demo && mail.is_some() {
            return Err(usage.into());
        }
        return host::open(
            demo,
            smoke,
            listen,
            palette,
            #[cfg(feature = "mail-demo")]
            mail,
        );
    }
    let name = args.next_if(|arg| !arg.starts_with('-'));
    let scene = offscreen::Scene::named(name).ok_or(usage)?;
    let scale = match (args.next(), args.next()) {
        (None, None) | (Some("--scale"), Some("1")) => 1.,
        (Some("--scale"), Some("2")) => 2.,
        _ => return Err(usage.into()),
    };
    if args.next().is_some() {
        return Err(usage.into());
    }

    let mut renderer = Renderer::new()?;
    let mut output = io::stdout().lock();
    offscreen::render(scene, |scene| {
        let mut image = renderer.offscreen(scene, scale)?;
        // The window's background is opaque. PAM uses RGBA, Metal uses BGRA.
        for pixel in image.pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        writeln!(
            output,
            "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR",
            image.width, image.height
        )
        .and_then(|()| output.write_all(&image.pixels))
        .map_err(|e| e.to_string())
    })
    .map(|_| ())
}

#[cfg(not(target_os = "macos"))]
fn native(_args: &[&str]) -> Result<(), String> {
    Err("the native renderer currently needs macOS. Use --headless for a session on stdin.".into())
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("lil: {error}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn flags_cannot_be_consumed_as_paths() {
    assert!(path_arg("").is_err());
    assert!(path_arg("--demo").is_err());
    assert!(path_arg("./--demo").is_ok());
}

#[test]
fn malformed_lines_are_rejected_without_losing_the_headless_session() {
    let mut input = b"tab new\r\n\xff\n".to_vec();
    input.extend(std::iter::repeat_n(b' ', COMMAND_LIMIT as usize + 2));
    input.extend_from_slice(b"tab close\nstatus");
    let mut output = Vec::new();
    headless(&input[..], &mut output).unwrap();
    let replies = std::str::from_utf8(&output)
        .unwrap()
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 4);
    assert!(replies[0].contains(r#""tabs":[1,2]"#));
    assert!(replies[1].contains("invalid_command"));
    assert_eq!(replies[1], replies[2]);
    assert_eq!(replies[0], replies[3]);
}
