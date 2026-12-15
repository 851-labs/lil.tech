//! Run the same multiplexer in a window, on standard input or as a replay.

mod commands;
mod demo;
#[cfg(target_os = "macos")]
mod host;
mod offscreen;
mod scene;
mod theme;
mod view;

const USAGE: &str = "lil [--demo] [--smoke MS]
lil --render [demo|tabs|hold] [--scale 1|2]
lil --headless";

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--help" | "-h"] => {
            println!(
                "{USAGE}\n\nWorkspace commands\n{}",
                lil_session::control::USAGE
            );
            Ok(())
        }
        ["--headless"] => {
            headless(std::io::stdin().lock(), std::io::stdout().lock()).map_err(|e| e.to_string())
        }
        _ => native(&args),
    }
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
        let demo = args.next_if_eq(&"--demo").is_some();
        let smoke = if args.next_if_eq(&"--smoke").is_some() {
            Some(args.next().and_then(|s| s.parse().ok()).ok_or(usage)?)
        } else {
            None
        };
        if args.next().is_some() {
            return Err(usage.into());
        }
        return host::open(demo, smoke);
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

fn main() {
    if let Err(error) = run() {
        eprintln!("lil: {error}");
        std::process::exit(1);
    }
}
