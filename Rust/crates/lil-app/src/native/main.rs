//! Render a multiplexer session with the native backend.

mod commands;
#[path = "../demo.rs"]
mod demo;
mod offscreen;
mod scene;
mod theme;
mod view;

#[cfg(target_os = "macos")]
fn run() -> Result<(), String> {
    use lil_macos::Renderer;
    use std::io::{self, Write};
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut args = args.iter().map(String::as_str).peekable();
    let usage = "usage: lil-native --render [demo|tabs|hold] [--scale 1|2]";
    if args.next() != Some("--render") {
        return Err(usage.into());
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
fn run() -> Result<(), String> {
    Err("the native renderer currently needs macOS".into())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("lil: {error}");
        std::process::exit(1);
    }
}
