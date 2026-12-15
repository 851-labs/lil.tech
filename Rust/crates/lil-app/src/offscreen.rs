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
//! `--render` plays the demo, `--render tabs` drags tabs about, and `--render hold` holds keys
//! down. Those two scenes have a pointer and a keyboard of their own: presses, moves, releases
//! and key repeats go into the window as mouse and key events, the way the system's would, so
//! they go through the same hit testing, key bindings and listeners.
//!
//! It shows what the app draws, at exactly 60 frames a second however long a frame took to
//! draw. It says nothing about how smoothly the app runs on a screen: for that, record the screen.

use std::io::Write;
use std::time::Duration;

use gpui::{
    App, AppContext, Entity, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, Window, WindowHandle, point, px,
};
use lil_layout::{Direction, TabId};
use lil_session::Action;

use crate::commands::Command;
use crate::view::WorkspaceView;

/// The motion's time between two frames.
const STEP: f32 = 1.0 / 60.0;
/// How many frames to go on for once everything has come to rest.
const TAIL: usize = 45;
/// How long a key is down before it starts to repeat, and how often it repeats then, in
/// seconds. These are the fastest that macOS's keyboard settings offer.
const REPEAT_AFTER: f32 = 0.25;
const REPEAT_EVERY: f32 = 1.0 / 30.0;

/// What to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// The demo's script, which the view plays itself.
    Demo,
    /// Tabs dragged along the tab bar, and interrupted while they are.
    Tabs,
    /// Keys held down until they repeat.
    Hold,
}

impl Scene {
    pub fn named(name: Option<&str>) -> Option<Self> {
        match name {
            None | Some("demo") => Some(Scene::Demo),
            Some("tabs") => Some(Scene::Tabs),
            Some("hold") => Some(Scene::Hold),
            Some(_) => None,
        }
    }

    fn steps(self) -> &'static [Step] {
        match self {
            Scene::Demo => &[],
            Scene::Tabs => TABS,
            Scene::Hold => HOLD,
        }
    }
}

/// One thing a scene does. Times are in seconds.
#[derive(Clone, Copy, Debug)]
enum Step {
    Wait(f32),
    Run(Action),
    /// Moves the pointer onto a tab, wherever the tab is by then, slowing down as it arrives.
    ToTab(u32, f32),
    /// Moves the pointer to a point along the tab bar, from 0 at its left end to 1 at its right,
    /// at a steady speed: let go right after, the pointer is still moving.
    ToBar(f32, f32),
    Press,
    Release,
    /// Holds a key down for this long: one press, then repeats.
    Hold(&'static str, f32),
}

use Step::*;

const TABS: &[Step] = &[
    // Four tabs, the last one with two panes, so that tabs can be told apart.
    Wait(0.3),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::NewTab),
    Wait(0.2),
    Run(Action::Split(Direction::Right)),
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
    Run(Action::NewTab),
    ToBar(0.8, 0.55),
    Run(Action::NextTab { forward: false }),
    ToBar(0.5, 0.4),
    Run(Action::CloseTab),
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

const HOLD: &[Step] = &[
    // Five tabs that can be told apart, with the first one active.
    Wait(0.3),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::Split(Direction::Down)),
    Wait(0.12),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::Split(Direction::Right)),
    Wait(0.12),
    Run(Action::NewTab),
    Wait(0.12),
    Run(Action::GoToTab(0)),
    Wait(1.0),
    // Next tab, held: every tab in turn, round the end and on. Then back the other way.
    Hold("cmd-shift-]", 3.0),
    Wait(0.9),
    Hold("cmd-shift-[", 1.6),
    Wait(0.9),
    // Four panes, and next pane held: the ring goes round them.
    Run(Action::Split(Direction::Right)),
    Wait(0.15),
    Run(Action::Split(Direction::Down)),
    Wait(0.15),
    Run(Action::Focus(Direction::Left)),
    Wait(0.15),
    Run(Action::Split(Direction::Down)),
    Wait(0.9),
    Hold("cmd-]", 2.0),
    Wait(0.7),
    // Zoom, held: it zooms once.
    Hold("cmd-shift-enter", 1.0),
    Wait(0.4),
    Hold("cmd-shift-enter", 0.1),
    Wait(0.6),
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
    /// How many key events the step that's under way has sent.
    keys_sent: usize,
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
                Wait(seconds) | ToTab(_, seconds) | ToBar(_, seconds) | Hold(_, seconds) => seconds,
                Run(action) => {
                    view.update(cx, |view, cx| view.run(Command::Workspace(action), cx));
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
            if let Hold(key, _) = step {
                // The press, then a repeat for every interval the key has been down past the
                // wait before repeating. The key events of a frame arrive before it's drawn.
                let due = if self.elapsed < REPEAT_AFTER {
                    1
                } else {
                    2 + ((self.elapsed - REPEAT_AFTER) / REPEAT_EVERY) as usize
                };
                if self.keys_sent == 0 {
                    let caption = format!("holding {}", shortcut(key));
                    view.update(cx, |view, _| view.draw_caption(Some(caption)));
                }
                while self.keys_sent < due {
                    let keystroke = Keystroke::parse(key).map_err(|error| error.to_string())?;
                    window.dispatch_event(
                        PlatformInput::KeyDown(KeyDownEvent {
                            keystroke,
                            is_held: self.keys_sent > 0,
                            prefer_character_input: false,
                        }),
                        cx,
                    );
                    self.keys_sent += 1;
                }
            }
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
                self.send_move(window, cx);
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
            if matches!(step, Hold(..)) {
                view.update(cx, |view, _| view.draw_caption(None));
            }
            self.next += 1;
            self.elapsed = 0.0;
            self.keys_sent = 0;
            self.from = self.pointer;
        }
        if self.steps.iter().any(|step| matches!(step, Press)) {
            let ((x, y), pressed) = (self.pointer, self.pressed);
            view.update(cx, |view, _| view.draw_pointer(x, y, pressed));
        }
        Ok(())
    }

    fn send_move(&self, window: &mut Window, cx: &mut App) {
        self.send(window, cx, |position, modifiers| {
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: self.pressed.then_some(MouseButton::Left),
                modifiers,
            })
        });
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

/// A key binding's keys, as macOS writes shortcuts: `⌘⇧]`.
fn shortcut(keys: &str) -> String {
    keys.split('-')
        .map(|key| match key {
            "cmd" => "⌘".to_string(),
            "shift" => "⇧".to_string(),
            "alt" => "⌥".to_string(),
            "ctrl" => "⌃".to_string(),
            "enter" => "↩".to_string(),
            key => key.to_uppercase(),
        })
        .collect()
}

pub fn render(scene: Scene, window: WindowHandle<WorkspaceView>, cx: &mut App) {
    cx.spawn(async move |cx| {
        // Let the window finish opening before the first frame.
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        let Ok(view) = window.entity(cx) else { return };
        view.update(cx, |view, _| view.start_replay(STEP, scene == Scene::Demo));

        // Even a hidden window inherits the real cursor position. A moving
        // divider can pass under it and light up in an otherwise identical run.
        let pointer = match scene {
            Scene::Tabs => (520.0, 150.0), // Below the tab bar, on its way in.
            Scene::Hold | Scene::Demo => (-1.0, -1.0),
        };
        let mut play = Play {
            steps: scene.steps(),
            next: 0,
            elapsed: 0.0,
            from: pointer,
            pointer,
            pressed: false,
            keys_sent: 0,
        };
        let Ok(()) = cx.update_window(window.into(), |_, window, cx| play.send_move(window, cx))
        else {
            return;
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
