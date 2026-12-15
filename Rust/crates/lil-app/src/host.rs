//! AppKit supplies the same monotonic clock for input and drawing.

use std::num::NonZeroU32;
use std::path::Path;
use std::time::Duration;

use lil_layout::{Axis, PaneId, TabId};
use lil_macos::access::{self, Item};
use lil_macos::window::{self, Cursor, Input, Mode, Response, Window};
use lil_scene::Scene;
use lil_session::control;

use crate::ipc::Server;
use crate::scene::Hit;
use crate::view::{Pointer, View};

pub fn open(demo: bool, smoke: Option<NonZeroU32>, listen: Option<&Path>) -> Result<(), String> {
    let (width, height) = if demo { (820., 560.) } else { (1040., 680.) };
    let lead = demo.then_some(if smoke.is_some() { 0. } else { 4. });
    let mut app = App::new(View::new(width, height, lead));
    if let Some(path) = listen {
        app.server = Some(
            Server::listen(path, window::wake).map_err(|e| format!("{} — {e}", path.display()))?,
        );
    }
    window::run(
        &mut app,
        width,
        height,
        smoke.map_or(Mode::Interactive, Mode::Smoke),
    )?;
    if smoke.is_some() {
        eprintln!(
            "Frames drawn {}. Active tab {}, focused pane {}.",
            app.frames,
            app.view.session.selection().active_tab.0,
            app.view.session.selection().focused_pane.0
        );
    }
    Ok(())
}

struct App {
    view: View,
    last: Option<Duration>,
    frames: usize,
    server: Option<Server>,
}

impl App {
    fn new(view: View) -> Self {
        Self {
            view,
            last: None,
            frames: 0,
            server: None,
        }
    }

    /// A key between draws accounts for time up to the key. The next draw
    /// only consumes the remainder. Long stalls leave some animation to see,
    /// but dragging needs the whole interval to measure release velocity.
    fn advance(&mut self, at: Duration) -> bool {
        let previous = self.last.unwrap_or(at);
        self.last = Some(at.max(previous));
        let elapsed = at.saturating_sub(previous);
        let dt = if self.view.session.workspace().held_tab().is_some() {
            elapsed
        } else {
            elapsed.min(Duration::from_millis(50))
        };
        self.view.step(dt.as_secs_f32())
    }

    fn pause(&mut self, moving: bool) {
        if !moving && !self.view.session.has_pointer_capture() {
            self.last = None;
        }
    }

    fn drain(&mut self) -> bool {
        let mut redraw = false;
        if let Some(server) = &self.server {
            let session = &mut self.view.session;
            server.drain(|line| {
                let reply = control::handle(session, session.time(), line);
                redraw |= reply.redraw;
                reply.json
            });
        }
        redraw
    }
}

impl Window for App {
    fn input(&mut self, at: Duration, input: Input, reduce_motion: bool) -> Response {
        self.view.reduce_motion = reduce_motion;
        let moving = self.advance(at);
        let mut reply = Response::default();
        let view = &mut self.view;
        let changed = match input {
            Input::Key {
                key,
                modifiers,
                repeated,
            } => {
                reply.handled = view.key(key, modifiers, repeated);
                reply.handled
            }
            Input::Press { x, y } => {
                reply.drag_window = view.hit(x, y) == Hit::TitleBar;
                view.pointer(Pointer::Press, x, y)
            }
            Input::Move { x, y, pressed } => {
                if let Hit::Divider(divider) = view.hit(x, y) {
                    reply.cursor = match divider.axis {
                        Axis::Horizontal => Cursor::Column,
                        Axis::Vertical => Cursor::Row,
                    };
                }
                view.pointer(Pointer::Move { pressed }, x, y)
            }
            Input::Release { x, y } => view.pointer(Pointer::Release, x, y),
            Input::Cancel => view.cancel(),
            Input::Resize { width, height } => {
                view.resize(width, height);
                // The worker can accept a request while AppKit is starting.
                if self.frames == 0 {
                    self.drain();
                }
                true
            }
            Input::MotionPreference => true,
            Input::Edit { .. } | Input::Scroll { .. } => false,
            Input::Wake => self.drain(),
            Input::ActivateTab(id) => {
                let session = &mut view.session;
                reply.handled = session.select_tab(session.time(), TabId(id)).is_ok();
                reply.handled
            }
            Input::FocusPane(id) => {
                let session = &mut view.session;
                let workspace = session.workspace();
                // A cached accessibility element can outlive the pane it describes.
                if workspace.pane_ids().contains(&PaneId(id))
                    && (!workspace.is_zoomed() || workspace.focused_pane() == PaneId(id))
                {
                    session.press_pane(session.time(), PaneId(id));
                    reply.handled = true;
                }
                reply.handled
            }
        };
        reply.redraw = moving || changed;
        self.pause(reply.redraw);
        reply
    }

    fn frame(&mut self, at: Duration, width: f32, height: f32) -> (Scene, bool) {
        self.view.resize(width, height);
        let more = self.advance(at);
        self.pause(more);
        self.frames += 1;
        let scene = self.view.draw();
        let selection = self.view.session.selection();
        access::publish(
            &items(&self.view),
            selection.active_tab.0,
            selection.focused_pane.0,
        );
        (scene, more)
    }
}

/// Keep the order from layout. Geometry comes from the frame we just drew.
/// Exiting nodes can be visible for a while after they stop taking input.
fn items(view: &View) -> Vec<Item> {
    let workspace = view.session.workspace();
    let tabs = &view.frame.tabs;
    let mut items = Vec::new();
    for id in workspace.tab_ids() {
        if let Some(tab) = tabs.iter().find(|tab| tab.id == id) {
            items.push(Item::tab(id.0, tab.pill));
        }
    }
    let page = tabs
        .iter()
        .find(|tab| tab.active)
        .and_then(|tab| tab.content.as_ref());
    for id in workspace.pane_ids() {
        if workspace.is_zoomed() && id != workspace.focused_pane() {
            continue;
        }
        // A focus change can precede the first frame of the incoming page.
        let pane = page.and_then(|page| page.panes.iter().find(|pane| pane.id == id));
        items.push(Item::pane(
            id.0,
            pane.map(|pane| pane.rect).unwrap_or_default(),
        ));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CMD;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn key(c: char) -> Input {
        Input::Key {
            key: c as u32,
            modifiers: CMD,
            repeated: false,
        }
    }

    #[test]
    fn a_key_between_frames_only_consumes_its_share_of_elapsed_time() {
        let mut app = App::new(View::new(820., 560., None));
        assert!(!app.frame(ms(0), 820., 560.).1);
        assert!(app.input(ms(1000), key('d'), false).redraw);
        assert!(app.frame(ms(1050), 820., 560.).1);
        assert!(app.input(ms(1065), key('w'), false).handled);
        assert_eq!(app.view.session.time().as_millis(), 65);
        app.frame(ms(1067), 820., 560.);
        assert_eq!(app.view.session.time().as_millis(), 67);
        app.frame(ms(2000), 820., 560.);
        assert_eq!(app.view.session.time().as_millis(), 117);
        app.input(ms(2000), Input::MotionPreference, true);
        assert!(!app.frame(ms(2016), 820., 560.).1);
        assert!(app.last.is_none());
    }

    #[test]
    fn an_idle_drag_keeps_elapsed_time_until_the_pointer_is_cancelled() {
        let mut app = App::new(View::new(820., 560., None));
        let press = Input::Press { x: 108., y: 18. };
        app.input(ms(0), press, false);
        let drag = Input::Move {
            x: 144.,
            y: 18.,
            pressed: true,
        };
        app.input(ms(10), drag, false);
        assert!(app.view.session.workspace().held_tab().is_some());
        app.frame(ms(20), 820., 560.);
        app.input(ms(1020), Input::Cancel, false);
        assert_eq!(app.view.session.time().as_millis(), 1020);
        assert!(app.view.session.workspace().held_tab().is_none());
        assert!(!app.view.session.has_pointer_capture());
    }

    #[test]
    fn accessibility_cannot_reopen_a_closing_tab_or_focus_a_departing_pane() {
        let mut app = App::new(View::new(820., 560., None));
        app.input(ms(0), key('t'), true);
        app.frame(ms(0), 820., 560.);
        assert_eq!(items(&app.view).len(), 3);
        assert!(app.input(ms(1), Input::ActivateTab(1), true).handled);
        assert_eq!(app.view.session.selection().active_tab, TabId(1));
        app.input(ms(2), key('w'), false);
        app.frame(ms(3), 820., 560.);
        assert_eq!(app.view.frame.tabs.len(), 2);
        assert_eq!(items(&app.view).len(), 2);
        assert!(!app.input(ms(4), Input::ActivateTab(1), false).handled);
        app.input(ms(5), key('d'), true);
        app.frame(ms(5), 820., 560.);
        assert!(app.input(ms(6), Input::FocusPane(2), false).handled);
        app.input(ms(7), key('w'), false);
        assert!(!app.input(ms(8), Input::FocusPane(2), false).handled);
        assert_eq!(app.view.session.selection().focused_pane, PaneId(3));
    }

    #[test]
    fn window_drag_and_resize_do_not_create_extra_panes() {
        let mut app = App::new(View::new(820., 560., None));
        let press = Input::Press { x: 760., y: 20. };
        assert!(app.input(ms(0), press, false).drag_window);
        let (scene, more) = app.frame(ms(10), 1000., 600.);
        assert!(!more);
        assert_eq!(scene.viewport().w, 1000.);
        assert_eq!(scene.viewport().h, 600.);
        assert!(!app.input(ms(20), key('q'), false).handled);
        assert_eq!(app.view.session.workspace().pane_ids().len(), 1);
    }
}
