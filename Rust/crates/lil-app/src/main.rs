//! Run the same multiplexer in a window, on standard input or as a replay.

mod commands;
mod demo;
#[cfg(target_os = "macos")]
mod host;
#[cfg(unix)]
mod ipc;
mod mcp;
mod menu;
mod offscreen;
mod palette;
mod scene;
mod theme;
mod view;
mod workspace_palette;

use std::process::ExitCode;

const USAGE: &str = "lil [--demo] [--palette] [--smoke MS] [--listen PATH]
lil --socket PATH COMMAND
lil --mcp PATH
lil --render [demo|tabs|hold|palette] [--scale 1|2]
lil --headless";

fn run() -> Result<ExitCode, String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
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
        }
        ["--mcp", path] => mcp::serve(std::path::Path::new(path)).map_err(|e| e.to_string())?,
        #[cfg(unix)]
        ["--socket", path, command @ ..] if !command.is_empty() => {
            let reply = ipc::request(std::path::Path::new(path), &command.join(" "))
                .map_err(|e| format!("{path} — {e}"))?;
            println!("{reply}");
            if !reply.starts_with(r#"{"ok":true,"#) {
                return Ok(ExitCode::FAILURE);
            }
        }
        ["--headless"] => headless(std::io::stdin().lock(), std::io::stdout().lock())
            .map_err(|e| e.to_string())?,
        _ => native(&args)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn headless(input: impl std::io::BufRead, mut output: impl std::io::Write) -> std::io::Result<()> {
    use lil_session::{Session, control};
    let mut session = Session::default();
    let (bar, content) = scene::bounds(1040., 680.);
    session.set_bounds(bar, content);
    for line in input.lines() {
        let reply = control::execute(&mut session, std::time::Duration::ZERO, &line?);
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
        while let Some(arg) = args.next() {
            match arg {
                "--demo" if !demo => demo = true,
                "--palette" if !palette => palette = true,
                "--smoke" if smoke.is_none() => {
                    smoke = Some(args.next().and_then(|s| s.parse().ok()).ok_or(usage)?)
                }
                "--listen" if listen.is_none() => {
                    listen = Some(std::path::Path::new(args.next().ok_or(usage)?))
                }
                _ => return Err(usage.into()),
            }
        }
        return host::open(demo, smoke, listen, palette);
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
