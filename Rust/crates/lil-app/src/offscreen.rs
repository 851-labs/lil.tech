//! Plays the demo without a screen: `lil --render`, in a build with the `offscreen` feature.
//!
//! GPUI only draws a window that's visible, so with the screen locked, or the window covered,
//! nothing moves and there's nothing to record. Here the window is never shown. Each frame is
//! drawn by hand, a sixtieth of a second of the motion's time after the last, rendered to a
//! texture, and written to standard output as a PAM image, which `ffmpeg` reads as a stream:
//!
//! ```sh
//! cargo run -p lil-app --features offscreen -- --render |
//!     ffmpeg -f image2pipe -c:v pam -framerate 60 -i - -pix_fmt yuv420p demo.mp4
//! ```
//!
//! It shows what the app draws, at exactly 60 frames a second however long a frame took to
//! draw. It says nothing about how smoothly the app runs on a screen: for that, record the screen.

use std::io::Write;
use std::time::Duration;

use gpui::{App, AppContext, WindowHandle};

use crate::view::WorkspaceView;

/// The motion's time between two frames.
const STEP: f32 = 1.0 / 60.0;
/// How many frames to go on for once everything has come to rest.
const TAIL: usize = 45;

pub fn render(window: WindowHandle<WorkspaceView>, cx: &mut App) {
    cx.spawn(async move |cx| {
        // Let the window finish opening before the first frame.
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        let Ok(view) = window.entity(cx) else { return };
        view.update(cx, |view, _| view.set_fixed_step(STEP));

        let mut output = std::io::stdout().lock();
        let mut at_rest = 0;
        while at_rest < TAIL {
            let image = cx.update_window(window.into(), |_, window, cx| {
                view.update(cx, |_, cx| cx.notify());
                window.draw(cx).clear(cx);
                window.render_to_image()
            });
            let image = match image {
                Ok(Ok(image)) => image,
                Ok(Err(error)) | Err(error) => {
                    eprintln!("lil: couldn't render a frame: {error:#}");
                    break;
                }
            };
            let header = format!(
                "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
                image.width(),
                image.height()
            );
            // Whatever reads the frames may stop early.
            if output
                .write_all(header.as_bytes())
                .and_then(|()| output.write_all(image.as_raw()))
                .is_err()
            {
                break;
            }
            at_rest = if view.read_with(cx, |view, _| view.is_at_rest()) {
                at_rest + 1
            } else {
                0
            };
        }
        output.flush().ok();
        cx.update(|cx| cx.quit());
    })
    .detach();
}
