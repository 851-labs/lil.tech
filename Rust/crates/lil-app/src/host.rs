//! AppKit supplies the same monotonic clock for input and drawing.

use std::num::NonZeroU32;
use std::path::Path;
use std::time::Duration;

use lil_layout::{Axis, PaneId, TabId};
use lil_macos::access::{self, Item};
use lil_macos::window::{self, Cursor, Edit, Input, Mode, Response, TextField, Window};
use lil_scene::Scene;
use lil_session::control;

use crate::commands::CMD;
use crate::ipc::Server;
#[cfg(feature = "mail-demo")]
use crate::mail::MailPane;
use crate::menu::{Menu, PLACEHOLDER};
use crate::scene::Hit;
use crate::view::{Pointer, View};

#[cfg(feature = "mail-demo")]
pub enum Inbox<'a> {
    Sample,
    Filter(&'a Path),
}

pub fn open(
    demo: bool,
    smoke: Option<NonZeroU32>,
    listen: Option<&Path>,
    palette: bool,
    #[cfg(feature = "mail-demo")] mail: Option<Inbox<'_>>,
) -> Result<(), String> {
    let (width, height) = if demo { (820., 560.) } else { (1040., 680.) };
    let lead = demo.then_some(if smoke.is_some() { 0. } else { 4. });
    let mut app = App::new(View::new(width, height, lead));
    #[cfg(feature = "mail-demo")]
    if let Some(inbox) = mail {
        let source = match inbox {
            Inbox::Sample => None,
            Inbox::Filter(path) => {
                eprintln!(
                    "lil: running trusted local Rust from {} on save, without a sandbox.",
                    path.display()
                );
                Some(path)
            }
        };
        app.mail = Some(MailPane::new(
            app.view.session.selection().focused_pane,
            source,
        ));
    }
    if palette {
        app.menu = Some(Menu::new(&app.view.session, width, height));
    }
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
    menu: Option<Menu>,
    #[cfg(feature = "mail-demo")]
    mail: Option<MailPane>,
    started: bool,
}

impl App {
    fn new(view: View) -> Self {
        Self {
            view,
            last: None,
            frames: 0,
            server: None,
            menu: None,
            #[cfg(feature = "mail-demo")]
            mail: None,
            started: false,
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
        #[cfg(feature = "mail-demo")]
        let mut redraw = self.mail.as_mut().is_some_and(|m| {
            m.app
                .finish(self.view.session.workspace().contains_pane(m.pane))
        });
        #[cfg(not(feature = "mail-demo"))]
        let mut redraw = false;
        if let Some(server) = &self.server {
            let session = &mut self.view.session;
            let tabs = self.menu.as_ref().map(|_| session.workspace().tab_ids());
            server.drain(|line| {
                #[cfg(feature = "mail-demo")]
                if line.split_whitespace().next() == Some("mail")
                    && let Some(mail) = self
                        .mail
                        .as_mut()
                        .filter(|m| session.workspace().contains_pane(m.pane))
                {
                    let reply = mail.app.command(line);
                    redraw |= reply.redraw;
                    return reply.json;
                }
                let reply = control::handle(session, session.time(), line);
                redraw |= reply.redraw;
                reply.json
            });
            if redraw
                && let (Some(menu), Some(before)) = (&mut self.menu, tabs)
                && before != session.workspace().tab_ids()
            {
                menu.choices
                    .replace(crate::workspace_palette::entries(session));
            }
        }
        redraw
    }

    fn sync_field(&self) {
        let field = self.menu.as_ref().map(|menu| TextField {
            id: NonZeroU32::MIN,
            bounds: menu.field(),
            initial: menu.choices.query(),
            placeholder: PLACEHOLDER,
        });
        #[cfg(feature = "mail-demo")]
        let field = field.or_else(|| self.mail.as_ref()?.field());
        window::set_field(field);
    }

    /// Keep the palette modal for workspace input. The field editor still
    /// receives standard editing shortcuts, composition and clipboard commands.
    fn menu_input(&mut self, event: &Input) -> Option<Response> {
        let mut response = Response {
            handled: true,
            redraw: true,
            ..Response::default()
        };
        if let Input::Key {
            key,
            modifiers: CMD,
            repeated,
        } = event
            && *key == 'k' as u32
        {
            if !repeated {
                if self.menu.take().is_none() {
                    self.view.cancel();
                    let (w, h) = self.view.size();
                    self.menu = Some(Menu::new(&self.view.session, w, h));
                }
                self.sync_field();
            }
            return Some(response);
        }
        let menu = self.menu.as_mut()?;
        let mut dismiss = false;
        let mut submit = false;
        match event {
            Input::Key { .. } => return Some(Response::default()),
            Input::Edit {
                field: 1,
                action,
                text,
            } => {
                menu.choices.set_query(text);
                match action {
                    Edit::Changed => {}
                    Edit::Up => menu.choices.step(false),
                    Edit::Down => menu.choices.step(true),
                    Edit::Submit => submit = true,
                    Edit::Cancel => dismiss = true,
                }
            }
            Input::Scroll { delta, .. } => response.redraw = menu.scroll(*delta),
            Input::Move { x, y, .. } => response.redraw = menu.hover(*x, *y),
            Input::Press { x, y } => {
                dismiss = !menu.contains(*x, *y);
                menu.press(*x, *y);
            }
            Input::Release { x, y } => submit = menu.release(*x, *y),
            Input::ActivateOption(id) => {
                if !menu.select_option(*id) {
                    return Some(Response::default());
                }
                submit = true;
            }
            Input::ActivateTab(_) | Input::FocusPane(_) | Input::ActivateControl(_) => {
                return Some(Response::default());
            }
            Input::Cancel => dismiss = true,
            _ => return None,
        }
        if submit && let Some(entry) = menu.choices.selected() {
            let at = self.view.session.time();
            // The socket can close a tab while the palette is open.
            let applied = control::handle(&mut self.view.session, at, &entry.id).redraw;
            response.handled = applied;
            dismiss = applied;
        }
        if dismiss {
            self.menu = None;
        }
        Some(response)
    }
}

impl Window for App {
    fn input(&mut self, at: Duration, input: Input, reduce_motion: bool) -> Response {
        self.view.reduce_motion = reduce_motion;
        let moving = self.advance(at);
        if let Some(mut response) = self.menu_input(&input) {
            response.redraw |= moving;
            self.pause(response.redraw);
            return response;
        }
        let mut reply = Response::default();
        let view = &mut self.view;
        let changed = match input {
            Input::Key {
                key,
                modifiers,
                repeated,
            } => {
                #[cfg(feature = "mail-demo")]
                if key == 'r' as u32
                    && [CMD, CMD | crate::commands::SHIFT].contains(&modifiers)
                    && let Some(mail) = self
                        .mail
                        .as_mut()
                        .filter(|m| view.session.selection().focused_pane == m.pane)
                {
                    reply.handled = repeated
                        || if modifiers == CMD {
                            mail.app.reload()
                        } else {
                            mail.app.rollback()
                        };
                }
                if !reply.handled {
                    reply.handled = view.key(key, modifiers, repeated);
                }
                reply.handled
            }
            Input::Press { x, y } => {
                let hit = view.hit(x, y);
                reply.drag_window = hit == Hit::TitleBar;
                let changed = view.pointer(Pointer::Press, x, y);
                #[cfg(feature = "mail-demo")]
                if let Some(mail) = &mut self.mail
                    && hit == Hit::Pane(mail.pane)
                    && view.session.selection().focused_pane == mail.pane
                {
                    reply.handled = mail.app.press(x, y);
                }
                changed || reply.handled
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
                if !self.started {
                    self.started = true;
                    #[cfg(feature = "mail-demo")]
                    if let Some(mail) = &mut self.mail {
                        mail.app.start();
                    }
                    self.drain();
                }
                true
            }
            Input::MotionPreference => true,
            #[cfg(feature = "mail-demo")]
            Input::Edit {
                field,
                action,
                text,
            } => {
                if let Some(mail) = self.mail.as_mut().filter(|m| {
                    view.session.selection().focused_pane == m.pane
                        && m.field().is_some_and(|f| f.id.get() == field)
                }) {
                    mail.app.edit(action, text);
                    reply.handled = true;
                }
                reply.handled
            }
            #[cfg(feature = "mail-demo")]
            Input::Scroll { x, y, delta } => {
                let hit = view.hit(x, y);
                self.mail
                    .as_mut()
                    .is_some_and(|m| hit == Hit::Pane(m.pane) && m.app.scroll(x, y, delta))
            }
            Input::ActivateOption(_) => false,
            #[cfg(feature = "mail-demo")]
            Input::ActivateControl(id) => {
                let (w, h) = view.size();
                let bounds = lil_scene::Rect::new(0., 0., w, h);
                if let Some(mail) = &mut self.mail
                    && live_pane(view, mail.pane)
                    && mail.app.activate_control(id, bounds)
                {
                    view.session.press_pane(view.session.time(), mail.pane);
                    reply.handled = true;
                }
                reply.handled
            }
            #[cfg(feature = "mail-demo")]
            Input::FileChanged => {
                let workspace = view.session.workspace();
                self.mail
                    .as_mut()
                    .is_some_and(|m| workspace.contains_pane(m.pane) && m.app.reload())
            }
            #[cfg(not(feature = "mail-demo"))]
            Input::Edit { .. }
            | Input::Scroll { .. }
            | Input::ActivateControl(_)
            | Input::FileChanged => false,
            Input::Wake => self.drain(),
            Input::ActivateTab(id) => {
                let session = &mut view.session;
                reply.handled = session.select_tab(session.time(), TabId(id)).is_ok();
                reply.handled
            }
            Input::FocusPane(id) => {
                if live_pane(view, PaneId(id)) {
                    view.session.press_pane(view.session.time(), PaneId(id));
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
        #[cfg(feature = "mail-demo")]
        if let Some(mail) = &mut self.mail
            && !self.view.session.workspace().contains_pane(mail.pane)
            && mail.app.stop()
            && !more
        {
            self.mail = None;
        }
        #[cfg(feature = "mail-demo")]
        let mut scene = if let Some(mail) = &mut self.mail {
            mail.draw(&mut self.view, self.menu.is_none())
        } else {
            self.view.draw()
        };
        #[cfg(not(feature = "mail-demo"))]
        let mut scene = self.view.draw();
        if let Some(menu) = &mut self.menu {
            menu.resize(width, height);
            menu.draw(&mut scene, true);
        }
        self.sync_field();
        if let Some(menu) = &self.menu {
            access::publish_options(menu.options());
        } else {
            let selection = self.view.session.selection();
            #[cfg(feature = "mail-demo")]
            let controls = self
                .mail
                .as_ref()
                .filter(|m| live_pane(&self.view, m.pane))
                .map(|m| m.app.controls(scene.viewport()))
                .unwrap_or_default();
            #[cfg(not(feature = "mail-demo"))]
            let controls = [];
            access::publish_controls(
                items(&self.view),
                selection.active_tab.0,
                selection.focused_pane.0,
                &controls,
            );
        }
        (scene, more)
    }
}

// An accessibility client can retain a control after its pane closes or leaves the active tab.
fn live_pane(view: &View, id: PaneId) -> bool {
    let workspace = view.session.workspace();
    workspace.pane_ids().contains(&id) && (!workspace.is_zoomed() || workspace.focused_pane() == id)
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

    #[cfg(feature = "mail-demo")]
    #[test]
    fn an_edit_for_the_previous_message_cannot_change_another_draft_or_query() {
        let mut app = App::new(View::new(1040., 680., None));
        app.mail = Some(MailPane::new(PaneId(1), None));
        app.frame(ms(0), 1040., 680.);
        let edit = || Input::Edit {
            field: 5,
            action: Edit::Changed,
            text: "Private reply".into(),
        };
        assert!(app.input(ms(1), edit(), false).handled);
        app.mail.as_mut().unwrap().app.command("mail select 1");
        assert!(!app.input(ms(2), edit(), false).handled);
        app.frame(ms(4), 1040., 680.);
        assert_eq!(app.mail.as_ref().unwrap().field().unwrap().initial, "");
        assert!(!app.input(ms(5), edit(), false).handled);
        app.input(ms(6), key('k'), false);
        assert!(!app.input(ms(7), edit(), false).handled);
        assert!(app.menu.as_ref().unwrap().choices.query().is_empty());
        app.input(ms(9), key('k'), false);
        app.mail.as_mut().unwrap().app.command("mail select 4");
        app.frame(ms(12), 1040., 680.);
        assert_eq!(
            app.mail.as_ref().unwrap().field().unwrap().initial,
            "Private reply"
        );
        app.input(ms(15), key('w'), true);
        app.frame(ms(17), 1040., 680.);
        assert!(app.mail.is_none());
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
    fn submit_in_the_palette_matches_a_shortcut_and_a_headless_command() {
        let mut app = App::new(View::new(820., 560., None));
        let mut shortcut = App::new(View::new(820., 560., None));
        let mut headless = View::new(820., 560., None);
        assert!(app.input(ms(0), key('k'), false).handled);
        let edit = |action| Input::Edit {
            field: 1,
            action,
            text: "split".into(),
        };
        for action in [Edit::Changed, Edit::Down, Edit::Submit] {
            app.input(ms(0), edit(action), false);
        }
        assert!(app.menu.is_none());
        let down = Input::Key {
            key: 'd' as u32,
            modifiers: CMD | crate::commands::SHIFT,
            repeated: false,
        };
        shortcut.input(ms(0), down, false);
        control::execute(&mut headless.session, ms(0), "pane split down");
        let target = headless.session.workspace().settled_panes();
        assert_eq!(target.len(), 2);
        assert!(target[1].1.y > target[0].1.y);
        assert_eq!(app.view.session.workspace().settled_panes(), target);
        assert_eq!(shortcut.view.session.workspace().settled_panes(), target);
        for at in [20, 50, 65, 150] {
            let (pal, _) = app.frame(ms(at), 820., 560.);
            let (keys, _) = shortcut.frame(ms(at), 820., 560.);
            assert_eq!(pal.commands(), keys.commands());
        }
    }

    #[test]
    fn palette_tracks_socket_edits_without_retargeting_a_press() {
        use std::os::unix::fs::DirBuilderExt;
        use std::sync::{OnceLock, mpsc};

        static WAKE: OnceLock<mpsc::Sender<()>> = OnceLock::new();
        let (tx, rx) = mpsc::channel();
        WAKE.set(tx).unwrap();
        let dir = std::env::temp_dir().join(format!("lil-menu-{}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let socket = dir.join("socket");
        let mut app = App::new(View::new(820., 560., None));
        app.server =
            Some(Server::listen(&socket, || WAKE.get().unwrap().send(()).unwrap()).unwrap());
        let run = |app: &mut App, command: &str| {
            std::thread::scope(|scope| {
                let reply = scope.spawn(|| crate::ipc::request(&socket, command).unwrap());
                rx.recv_timeout(Duration::from_secs(5)).unwrap();
                assert!(app.input(ms(0), Input::Wake, false).redraw);
                assert!(reply.join().unwrap().starts_with(r#"{"ok":true,"#));
            });
        };

        app.input(ms(0), key('k'), false);
        app.menu.as_mut().unwrap().choices.set_query("select tab");
        run(&mut app, "tab new");
        let menu = app.menu.as_mut().unwrap();
        let (id, _, row, _) = menu.options().nth(1).unwrap();
        menu.press(row.x, row.y);
        run(&mut app, "tab move left");
        let menu = app.menu.as_mut().unwrap();
        assert_eq!(menu.choices.query(), "select tab");
        assert_eq!(menu.choices.selected().unwrap().id, "tab select 2");
        assert_eq!(menu.choices.selected().unwrap().shortcut, "⌘1");
        assert_eq!(menu.options().next().unwrap().0, id);
        assert!(!menu.release(row.x, row.y));

        // Close tab 2 and give its original row to tab 3.
        run(&mut app, "tab close");
        run(&mut app, "tab new");
        let menu = app.menu.as_ref().unwrap();
        let (new_id, label, _, _) = menu.options().nth(1).unwrap();
        assert_eq!(label, "select tab 3");
        assert_ne!(new_id, id);
        assert!(!app.input(ms(0), Input::ActivateOption(id), false).handled);
        assert!(app.menu.is_some());
        drop(app);
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn an_accessibility_press_follows_the_command_when_filtering_moves_it() {
        let mut app = App::new(View::new(820., 560., None));
        app.input(ms(0), key('k'), false);
        let find = |app: &App, label: &str| {
            app.menu
                .as_ref()
                .unwrap()
                .options()
                .find(|&(_, l, _, _)| l == label)
                .unwrap()
                .0
        };
        let first = find(&app, "new tab");
        let down = find(&app, "split pane down");
        app.input(
            ms(1),
            Input::Edit {
                field: 1,
                action: Edit::Changed,
                text: "down split".into(),
            },
            false,
        );
        assert_eq!(find(&app, "split pane down"), down);
        assert!(!app.input(ms(2), Input::ActivateTab(1), false).handled);
        assert!(
            !app.input(ms(3), Input::ActivateOption(first), false)
                .handled
        );
        assert!(app.input(ms(4), Input::ActivateOption(down), false).handled);
        assert!(app.menu.is_none());
        assert!(!app.input(ms(5), Input::ActivateOption(down), false).handled);
        let panes = app.view.session.workspace().settled_panes();
        assert_eq!(panes.len(), 2);
        assert!(panes[1].1.y > panes[0].1.y);
    }

    #[test]
    fn cancel_an_empty_search_or_click_outside_without_touching_the_workspace() {
        let mut app = App::new(View::new(820., 560., None));
        app.input(ms(0), key('k'), false);
        app.input(
            ms(1),
            Input::Edit {
                field: 1,
                action: Edit::Submit,
                text: "no match".into(),
            },
            false,
        );
        assert!(app.menu.is_some());
        let reply = app.input(ms(2), Input::Press { x: 10., y: 20. }, false);
        assert!(!reply.drag_window);
        assert!(app.menu.is_none());
        assert!(!app.view.session.has_pointer_capture());
        app.input(ms(3), key('k'), false);
        app.input(
            ms(4),
            Input::Edit {
                field: 1,
                action: Edit::Cancel,
                text: String::new(),
            },
            false,
        );
        assert!(app.menu.is_none());
        assert_eq!(app.view.session.workspace().tab_ids(), [TabId(1)]);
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

    #[cfg(feature = "mail-demo")]
    #[test]
    fn mail_controls_cannot_cross_the_palette_or_act_on_hidden_and_closed_panes() {
        let mut app = App::new(View::new(1040., 680., None));
        app.mail = Some(MailPane::new(PaneId(1), None));
        let frame = |app: &mut App| {
            app.frame(ms(0), 1040., 680.);
        };
        let send = |app: &mut App, input| app.input(ms(0), input, true).handled;
        frame(&mut app);
        assert!(send(&mut app, Input::ActivateControl(1)));
        assert!(!send(&mut app, Input::ActivateOption(1)));
        assert!(send(&mut app, key('k')));
        assert!(!send(&mut app, Input::ActivateControl(4)));
        assert!(app.menu.is_some());
        assert!(send(&mut app, key('k')));
        assert!(send(&mut app, key('t')));
        assert!(!send(&mut app, Input::ActivateControl(4)));
        assert!(send(&mut app, Input::ActivateTab(1)));
        assert!(send(&mut app, key('d')));
        frame(&mut app);
        let zoom = || Input::Key {
            key: 13,
            modifiers: CMD | crate::commands::SHIFT,
            repeated: false,
        };
        assert!(send(&mut app, zoom()));
        assert!(!send(&mut app, Input::ActivateControl(4)));
        assert!(send(&mut app, zoom()));
        frame(&mut app);
        assert!(send(&mut app, Input::ActivateControl(4)));
        assert_eq!(app.view.session.selection().focused_pane, PaneId(1));
        assert!(send(&mut app, key('w')));
        assert!(!send(&mut app, Input::ActivateControl(1)));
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
