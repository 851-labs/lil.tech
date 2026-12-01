//! Plays a scene without a screen: `lil --render`, in a build with the `offscreen` feature.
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
//! `--render` plays the demo, and `--render tabs` drags tabs about. That scene has a pointer of
//! its own: its presses, moves and releases go into the window as mouse events, the way the
//! system's would, so they go through the same hit testing and the same listeners.
//!
//! It shows what the app draws, at exactly 60 frames a second however long a frame took to
//! draw. It says nothing about how smoothly the app runs on a screen: for that, record the screen.

use std::io::Write;
use std::time::Duration;

use gpui::{
    App, AppContext, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, Window, WindowHandle, point, px,
};
use lil_layout::{Direction, TabId};

use crate::commands::Command;
use crate::view::WorkspaceView;

/// The motion's time between two frames.
const STEP: f32 = 1.0 / 60.0;
/// How many frames to go on for once everything has come to rest.
const TAIL: usize = 45;

/// What to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// The demo's script, which the view plays itself.
    Demo,
    /// Tabs dragged along the tab bar, and interrupted while they are.
    Tabs,
}

impl Scene {
    pub fn named(name: Option<&str>) -> Option<Self> {
        match name {
            None | Some("demo") => Some(Scene::Demo),
            Some("tabs") => Some(Scene::Tabs),
            Some(_) => None,
        }
    }

    fn steps(self) -> &'static [Step] {
        match self {
            Scene::Demo => &[],
            Scene::Tabs => TABS,
        }
    }
}

/// One thing a scene does. Times are in seconds.
#[derive(Clone, Copy, Debug)]
enum Step {
    Wait(f32),
    Run(Command),
    /// Moves the pointer onto a tab, wherever the tab is by then, slowing down as it arrives.
    ToTab(u32, f32),
    /// Moves the pointer to a point along the tab bar, from 0 at its left end to 1 at its right,
    /// at a steady speed: let go right after, the pointer is still moving.
    ToBar(f32, f32),
    Press,
    Release,
}

use Step::*;

const TABS: &[Step] = &[
    // Four tabs, the last one with two panes, so that tabs can be told apart.
    Wait(0.3),
    Run(Command::NewTab),
    Wait(0.12),
    Run(Command::NewTab),
    Wait(0.12),
    Run(Command::NewTab),
    Wait(0.2),
    Run(Command::Split(Direction::Right)),
    Wait(0.8),
    // A press that doesn't move is a click: it selects the tab.
    ToTab(2, 0.5),
    Press,
    Wait(0.1),
    Release,
    Wait(0.6),
    // Dragged to the far end, the tabs it passes make way. Let go at rest, it settles.
    Press,
    ToBar(0.9, 0.8),
    Wait(0.15),
    Release,
    Wait(0.7),
    // A drag that things happen to: a tab opens, the keyboard switches tabs, a tab closes.
    ToTab(1, 0.45),
    Press,
    ToBar(0.42, 0.4),
    Run(Command::NewTab),
    ToBar(0.8, 0.55),
    Run(Command::NextTab { forward: false }),
    ToBar(0.5, 0.4),
    Run(Command::CloseTab),
    ToBar(0.12, 0.5),
    Wait(0.1),
    Release,
    Wait(0.7),
    // Thrown: let go while it's moving, it keeps its speed. Then caught while it still slides.
    ToTab(4, 0.4),
    Press,
    ToBar(0.3, 0.22),
    Release,
    Wait(0.1),
    ToTab(4, 0.1),
    Press,
    ToBar(0.75, 0.5),
    Wait(0.12),
    Release,
    Wait(0.5),
];

/// A scene part way through, and its pointer.
struct Play {
    steps: &'static [Step],
    next: usize,
    /// How long the step that's under way has been.
    elapsed: f32,
    /// Where the pointer was when that step began.
    from: (f32, f32),
    pointer: (f32, f32),
    pressed: bool,
}

impl Play {
    fn is_over(&self) -> bool {
        self.next == self.steps.len()
    }

    /// Does what the scene does in the next `dt` seconds.
    fn advance(
        &mut self,
        mut dt: f32,
        view: &Entity<WorkspaceView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<(), String> {
        while let Some(&step) = self.steps.get(self.next) {
            let seconds = match step {
                Wait(seconds) | ToTab(_, seconds) | ToBar(_, seconds) => seconds,
                Run(command) => {
                    view.update(cx, |view, cx| view.run(command, cx));
                    0.0
                }
                Press => {
                    // A press that misses the tabs would drag the window instead.
                    let (x, y) = self.pointer;
                    let on_a_tab = view.read(cx).workspace().frame().tabs.iter().any(|tab| {
                        x >= tab.pill.x
                            && x < tab.pill.right()
                            && y >= tab.pill.y
                            && y < tab.pill.bottom()
                    });
                    if !on_a_tab {
                        return Err(format!("step {}: no tab at {x}, {y} to press", self.next));
                    }
                    self.pressed = true;
                    self.send(window, cx, |position, modifiers| {
                        PlatformInput::MouseDown(MouseDownEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers,
                            click_count: 1,
                            first_mouse: false,
                        })
                    });
                    0.0
                }
                Release => {
                    self.pressed = false;
                    self.send(window, cx, |position, modifiers| {
                        PlatformInput::MouseUp(MouseUpEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers,
                            click_count: 1,
                        })
                    });
                    0.0
                }
            };
            let used = dt.min(seconds - self.elapsed);
            self.elapsed += used;
            dt -= used;
            let progress = if seconds > 0.0 {
                (self.elapsed / seconds).min(1.0)
            } else {
                1.0
            };
            let workspace = view.read(cx).workspace();
            let bar = workspace.bar();
            let target = match step {
                ToTab(id, _) => {
                    let tabs = workspace.frame().tabs;
                    let tab = tabs.iter().find(|tab| tab.id == TabId(id));
                    let tab = tab.ok_or(format!("step {}: there's no tab {id}", self.next))?;
                    // Smoothstep: it slows down as it arrives. It arrives beside the tab's name,
                    // not on it.
                    let eased = progress * progress * (3.0 - 2.0 * progress);
                    Some((
                        tab.pill.x + tab.pill.w * 0.78,
                        tab.pill.y + tab.pill.h * 0.6,
                        eased,
                    ))
                }
                ToBar(fraction, _) => {
                    Some((bar.x + bar.w * fraction, bar.y + bar.h / 2.0, progress))
                }
                _ => None,
            };
            if let Some((x, y, progress)) = target {
                let (from_x, from_y) = self.from;
                self.pointer = (
                    from_x + (x - from_x) * progress,
                    from_y + (y - from_y) * progress,
                );
                let pressed = self.pressed;
                self.send(window, cx, |position, modifiers| {
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: pressed.then_some(MouseButton::Left),
                        modifiers,
                    })
                });
            }
            if self.elapsed < seconds {
                // The step isn't over, and the time is used up.
                break;
            }
            let workspace = view.read(cx).workspace();
            eprintln!(
                "{:>2} {step:?}: tabs {:?}, active {:?}, held {:?}",
                self.next,
                workspace
                    .tab_ids()
                    .iter()
                    .map(|id| id.0)
                    .collect::<Vec<_>>(),
                workspace.active_tab().0,
                workspace.held_tab().map(|id| id.0),
            );
            self.next += 1;
            self.elapsed = 0.0;
            self.from = self.pointer;
        }
        let ((x, y), pressed) = (self.pointer, self.pressed);
        view.update(cx, |view, _| view.draw_pointer(x, y, pressed));
        Ok(())
    }

    /// Puts a mouse event into the window, at the pointer.
    fn send(
        &self,
        window: &mut Window,
        cx: &mut App,
        event: impl FnOnce(gpui::Point<gpui::Pixels>, Modifiers) -> PlatformInput,
    ) {
        let position = point(px(self.pointer.0), px(self.pointer.1));
        window.dispatch_event(event(position, Modifiers::default()), cx);
    }
}

pub fn render(scene: Scene, window: WindowHandle<WorkspaceView>, cx: &mut App) {
    cx.spawn(async move |cx| {
        // Let the window finish opening before the first frame.
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        let Ok(view) = window.entity(cx) else { return };
        view.update(cx, |view, _| view.set_fixed_step(STEP));

        let mut play = Play {
            steps: scene.steps(),
            next: 0,
            elapsed: 0.0,
            // Below the tab bar, on its way in.
            from: (520.0, 150.0),
            pointer: (520.0, 150.0),
            pressed: false,
        };
        let mut output = std::io::stdout().lock();
        let mut at_rest = 0;
        while at_rest < TAIL {
            let image = cx.update_window(window.into(), |_, window, cx| {
                if !play.steps.is_empty() {
                    play.advance(STEP, &view, window, cx)?;
                }
                view.update(cx, |_, cx| cx.notify());
                window.draw(cx).clear(cx);
                window
                    .render_to_image()
                    .map_err(|error| format!("{error:#}"))
            });
            let image = match image.map_err(|error| format!("{error:#}")).flatten() {
                Ok(image) => image,
                Err(error) => {
                    eprintln!("lil: couldn't render a frame: {error}");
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
            at_rest = if play.is_over() && view.read_with(cx, |view, _| view.is_at_rest()) {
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
