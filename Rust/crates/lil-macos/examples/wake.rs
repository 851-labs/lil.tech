//! Exercise a real display link without activating the app or taking focus.
//! Run with `cargo run -p lil-macos --example wake` in a logged-in session.

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    use lil_macos::window::{self, Input, Mode, Response, Window};
    use lil_scene::{Color, Rect, Scene};
    use std::time::Duration;

    #[derive(Default)]
    struct Probe {
        frames: Vec<Duration>,
        wake: Option<Duration>,
    }

    impl Window for Probe {
        fn input(&mut self, at: Duration, input: Input, _: bool) -> Response {
            let redraw = input == Input::Wake;
            if redraw {
                self.wake = Some(at);
            }
            Response {
                redraw,
                ..Response::default()
            }
        }

        fn frame(&mut self, at: Duration, width: f32, height: f32) -> (Scene, bool) {
            self.frames.push(at);
            if self.frames.len() == 3 {
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(250));
                    window::wake();
                });
            }
            let mut scene = Scene::new(Rect::new(0., 0., width, height));
            scene.rect(scene.viewport(), Color::rgb(0x191921));
            (scene, self.frames.len() < 3)
        }
    }

    let mut probe = Probe::default();
    window::run(
        &mut probe,
        520.,
        340.,
        Mode::Smoke(1_000.try_into().unwrap()),
    )?;
    let wake = probe.wake.ok_or("worker did not wake the event loop")?;
    let frames = probe.frames;
    assert_eq!(
        frames.len(),
        4,
        "expected three frames, a pause and one redraw"
    );
    assert!(frames[2] <= wake && frames[3] >= wake);
    println!(
        "Three frames, {:.1?} asleep, next draw callback {:.1?} after wake.",
        wake - frames[2],
        frames[3] - wake
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This check needs a macOS display.");
}
