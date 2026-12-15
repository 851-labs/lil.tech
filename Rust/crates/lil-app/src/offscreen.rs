//! Play a scene at 60 frames per second of simulated time without opening a window.
//! The driver writes each frame to standard output as a PAM image.
//!
//! ```sh
//! cargo run -p lil-app -- --render |
//!     ffmpeg -f image2pipe -c:v pam -framerate 60 -i - -pix_fmt yuv420p demo.mp4
//! ```
//!
//! `--render` plays the demo. `--render tabs` drags tabs and `--render hold` holds
//! shortcuts. Both use the same pointer and key handlers as the window.

use crate::scene::Hit;
use crate::view::{Pointer, View};
use lil_layout::{Direction, TabId};
use lil_session::Action;

use crate::commands::{CMD, Command, SHIFT};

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
    /// The driver plays the same script as the live window.
    Demo,
    /// Tabs dragged along the tab bar, and interrupted while they are.
    Tabs,
    /// Keys held down until they repeat.
    Hold,
    /// A single frame of the command palette with a sample query.
    Palette,
    #[cfg(all(target_os = "macos", feature = "mail-demo"))]
    Mail,
}

impl Scene {
    pub fn named(name: Option<&str>) -> Option<Self> {
        match name {
            None | Some("demo") => Some(Scene::Demo),
            Some("tabs") => Some(Scene::Tabs),
            Some("hold") => Some(Scene::Hold),
            Some("palette") => Some(Scene::Palette),
            #[cfg(all(target_os = "macos", feature = "mail-demo"))]
            Some("mail") => Some(Scene::Mail),
            Some(_) => None,
        }
    }

    fn steps(self) -> &'static [Step] {
        match self {
            Scene::Demo | Scene::Palette => &[],
            #[cfg(all(target_os = "macos", feature = "mail-demo"))]
            Scene::Mail => &[],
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
    /// Move at constant speed from the current position to a fraction of the bar's width.
    /// An immediate release carries that velocity into the throw.
    ToBar(f32, f32),
    Press,
    Release,
    /// Unmodified key, modifier flags and seconds to hold for.
    Hold(char, u32, f32),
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
    Hold(']', CMD | SHIFT, 3.0),
    Wait(0.9),
    Hold('[', CMD | SHIFT, 1.6),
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
    Hold(']', CMD, 2.0),
    Wait(0.7),
    // Zoom, held: it zooms once.
    Hold('\r', CMD | SHIFT, 1.0),
    Wait(0.4),
    Hold('\r', CMD | SHIFT, 0.1),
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
    caption: Option<String>,
}

impl Play {
    fn is_over(&self) -> bool {
        self.next == self.steps.len()
    }

    fn advance(&mut self, mut dt: f32, view: &mut View) -> Result<(), String> {
        while let Some(&step) = self.steps.get(self.next) {
            let seconds = match step {
                Wait(seconds) | ToTab(_, seconds) | ToBar(_, seconds) => seconds,
                Run(action) => {
                    view.run(Command::Workspace(action));
                    0.0
                }
                Press => {
                    // A press that misses the tabs would drag the window instead.
                    let (x, y) = self.pointer;
                    if !matches!(view.hit(x, y), Hit::Tab(_)) {
                        return Err(format!("step {}: no tab at {x}, {y} to press", self.next));
                    }
                    self.pressed = true;
                    view.pointer(Pointer::Press, x, y);
                    0.0
                }
                Release => {
                    self.pressed = false;
                    view.pointer(Pointer::Release, self.pointer.0, self.pointer.1);
                    0.0
                }
                Hold(key, modifiers, seconds) => {
                    // Submit every OS repeat. The session decides which ones count.
                    let due = if self.elapsed < REPEAT_AFTER {
                        1
                    } else {
                        2 + ((self.elapsed - REPEAT_AFTER) / REPEAT_EVERY) as usize
                    };
                    if self.keys_sent == 0 {
                        self.caption = Some(holding(key, modifiers));
                    }
                    while self.keys_sent < due {
                        view.key(key as u32, modifiers, self.keys_sent > 0);
                        self.keys_sent += 1;
                    }
                    seconds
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
            let target = match step {
                ToTab(id, _) => {
                    let tabs = view.session.workspace().frame().tabs;
                    let tab = tabs.iter().find(|tab| tab.id == TabId(id));
                    let tab =
                        tab.ok_or_else(|| format!("step {}: there's no tab {id}", self.next))?;
                    // Smoothstep slows the pointer as it arrives beside the tab's name.
                    let eased = progress * progress * (3.0 - 2.0 * progress);
                    Some((
                        tab.pill.x + tab.pill.w * 0.78,
                        tab.pill.y + tab.pill.h * 0.6,
                        eased,
                    ))
                }
                ToBar(fraction, _) => {
                    let bar = view.session.workspace().bar();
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
                view.pointer(
                    Pointer::Move {
                        pressed: self.pressed,
                    },
                    self.pointer.0,
                    self.pointer.1,
                );
            }
            if self.elapsed < seconds {
                // The step isn't over, and the time is used up.
                break;
            }
            let workspace = view.session.workspace();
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
            self.caption = None;
            self.next += 1;
            self.elapsed = 0.0;
            self.keys_sent = 0;
            self.from = self.pointer;
        }
        Ok(())
    }
}

fn holding(key: char, modifiers: u32) -> String {
    let cmd = if modifiers & CMD != 0 { "⌘" } else { "" };
    let shift = if modifiers & SHIFT != 0 { "⇧" } else { "" };
    let key = if key == '\r' {
        '↩'
    } else {
        key.to_ascii_uppercase()
    };
    format!("holding {cmd}{shift}{key}")
}

pub fn render(
    scene: Scene,
    mut present: impl FnMut(&lil_scene::Scene) -> Result<(), String>,
) -> Result<View, String> {
    #[cfg(all(target_os = "macos", feature = "mail-demo"))]
    if scene == Scene::Mail {
        let mut view = View::new(1040., 680., None);
        let mut mail = crate::mail::Mail::new(view.session.selection().focused_pane, None);
        present(&crate::mail::draw(&mut mail, &mut view, false))?;
        return Ok(view);
    }
    let mut view = View::new(820., 560., (scene == Scene::Demo).then_some(0.5));
    if scene == Scene::Palette {
        view.run(Command::Workspace(Action::Split(Direction::Right)));
        view.session.finish_animations();
        let mut drawing = view.draw();
        let mut menu = crate::menu::Menu::new(&view.session, 820., 560.);
        menu.choices.set_query("pane");
        menu.choices.step(true);
        menu.draw(&mut drawing, false);
        present(&drawing)?;
        return Ok(view);
    }

    // Start below the tab bar or outside the window. The real cursor should
    // never highlight a divider as it passes underneath.
    let pointer = match scene {
        Scene::Tabs => (520.0, 150.0),
        _ => (-1.0, -1.0),
    };
    view.pointer(Pointer::Move { pressed: false }, pointer.0, pointer.1);
    let mut play = Play {
        steps: scene.steps(),
        next: 0,
        elapsed: 0.0,
        from: pointer,
        pointer,
        pressed: false,
        keys_sent: 0,
        caption: None,
    };
    let mut at_rest = 0;
    while at_rest < TAIL {
        play.advance(STEP, &mut view)?;
        let (x, y) = play.pointer;
        let cursor = (scene == Scene::Tabs).then_some((x, y, play.pressed));
        view.overlay.caption.clone_from(&play.caption);
        view.overlay.pointer = cursor;
        let idle = !view.step(STEP);
        present(&view.draw())?;
        at_rest = if play.is_over() && idle {
            at_rest + 1
        } else {
            0
        };
    }
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_scripts_settle_and_release_their_input() {
        for scene in [Scene::Demo, Scene::Tabs, Scene::Hold] {
            let mut frames = 0;
            let mut view = render(scene, |drawing| {
                frames += 1;
                assert!(!drawing.commands().is_empty());
                assert!(frames < 1800, "{scene:?} still moving after 30 seconds");
                Ok(())
            })
            .unwrap();
            assert!(!view.step(STEP));
            assert!(!view.session.has_pointer_capture());
            let workspace = view.session.workspace();
            let tabs: Vec<_> = workspace.tab_ids().into_iter().map(|tab| tab.0).collect();
            match scene {
                Scene::Demo => assert_eq!(tabs, [1]),
                Scene::Palette => unreachable!(),
                #[cfg(all(target_os = "macos", feature = "mail-demo"))]
                Scene::Mail => unreachable!(),
                Scene::Tabs => {
                    assert_eq!(tabs, [1, 5, 4, 2]);
                    assert_eq!(workspace.active_tab(), TabId(4));
                }
                Scene::Hold => {
                    assert_eq!(tabs, [1, 2, 3, 4, 5]);
                    assert_eq!(workspace.active_tab(), TabId(5));
                    assert!(!workspace.is_zoomed());
                }
            }
        }
    }

    #[test]
    fn a_closed_output_stops_the_replay_immediately() {
        let mut frames = 0;
        let result = render(Scene::Demo, |_| {
            frames += 1;
            Err("closed".to_owned())
        });
        assert_eq!(result.err().as_deref(), Some("closed"));
        assert_eq!(frames, 1);
    }
}
