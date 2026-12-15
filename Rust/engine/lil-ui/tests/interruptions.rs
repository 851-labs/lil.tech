use lil_ui::{Action, App, ButtonStyle, Context, Event, Input, Key, KeyPress, Rect, Runtime, Ui};
use std::time::Duration;

const ZERO: Duration = Duration::ZERO;
const PRESS: Event = Event::Input(Input::Press { x: 1., y: 1. });
const RELEASE: Event = Event::Input(Input::Release { x: 1., y: 1. });

#[derive(Clone, Copy)]
enum Intent {
    Click,
    Start,
    Reject,
}
#[derive(Default)]
struct Probe {
    moving: bool,
    landed: bool,
    clicks: usize,
    handles_escape: bool,
}
impl App for Probe {
    type Action = Intent;
    const ACTIONS: &'static [Action<Intent>] = &[Action::new("start", "Start", Intent::Start)];
    fn update(&mut self, intent: Intent) -> Result<(), String> {
        match intent {
            Intent::Click => self.clicks += 1,
            Intent::Start => self.moving = true,
            Intent::Reject => return Err("no".into()),
        }
        Ok(())
    }
    fn shortcut(&self, key: KeyPress) -> Option<Intent> {
        (key.key == Key::Char('x')).then_some(Intent::Reject)
    }
    fn event(&mut self, e: &Event, _: Context) -> bool {
        matches!(e, Event::Input(Input::Move { pressed: false, .. }))
            || (self.handles_escape && *e == Event::Key(KeyPress::new(Key::Escape)))
    }
    fn animate(&mut self, at: Duration, reduce: bool) -> bool {
        if self.moving && (reduce || at >= Duration::from_millis(150)) {
            self.moving = false;
            self.landed = true;
        }
        self.moving
    }
    fn view(&self, ui: &mut Ui<Intent>) {
        ui.button(
            if self.landed { 2 } else { 1 },
            ui.bounds(),
            "Click",
            Intent::Click,
            ButtonStyle::default(),
        );
    }
}

#[test]
fn an_animation_that_finishes_on_its_first_frame_still_updates_the_view() {
    let mut rt = Runtime::new(Probe::default(), 100., 100.);
    rt.draw(ZERO);
    rt.command(ZERO, "start").unwrap();
    rt.draw(Duration::from_secs(2));
    assert!(rt.model().landed && !rt.needs_frame());
    assert!(
        rt.bounds(2).is_some(),
        "the app settled, but the old hit targets remain"
    );
}

#[test]
fn reduced_motion_immediately_displays_the_activated_state() {
    let mut rt = Runtime::new(Probe::default(), 100., 100.);
    rt.set_reduced_motion(true);
    rt.draw(ZERO);
    rt.command(ZERO, "start").unwrap();
    rt.draw(ZERO);
    assert!(rt.model().landed);
    assert!(
        rt.bounds(2).is_some(),
        "the app settled, but the old hit targets remain"
    );
}

#[test]
fn replacing_a_pressed_control_with_a_label_stops_its_spring() {
    struct ReadOnly(bool);
    impl App for ReadOnly {
        type Action = ();
        const ACTIONS: &'static [Action<()>] = &[Action::new("lock", "Stop editing", ())];

        fn update(&mut self, (): ()) -> Result<(), String> {
            self.0 = true;
            Ok(())
        }

        fn view(&self, ui: &mut Ui<()>) {
            if self.0 {
                ui.label(
                    1,
                    ui.bounds(),
                    "Done",
                    14.,
                    lil_ui::Color::rgb(0),
                    false,
                    lil_ui::Align::Left,
                );
            } else {
                ui.button(1, ui.bounds(), "Done", (), ButtonStyle::default());
            }
        }
    }

    let mut rt = Runtime::new(ReadOnly(false), 100., 32.);
    rt.input(ZERO, PRESS);
    assert!(rt.is_animating());
    let at = Duration::from_millis(20);
    rt.command(at, "lock").unwrap();
    rt.draw(at);
    assert_eq!(rt.captured(), None);
    assert_eq!(rt.focused(), None);
    assert!(!rt.needs_frame());
}

#[test]
fn a_custom_unpressed_move_ends_capture() {
    let mut rt = Runtime::new(Probe::default(), 100., 100.);
    rt.input(ZERO, PRESS);
    rt.input(
        ZERO,
        Event::Input(Input::Move {
            x: 2.,
            y: 1.,
            pressed: false,
        }),
    );
    let capture = rt.captured();
    rt.input(ZERO, RELEASE);
    assert_eq!((capture, rt.model().clicks), (None, 0));
}

#[test]
fn escape_cancels_a_pending_click_even_when_the_app_handles_it() {
    for handles_escape in [false, true] {
        let mut rt = Runtime::new(
            Probe {
                handles_escape,
                ..Probe::default()
            },
            100.,
            100.,
        );
        let escape = Event::Key(KeyPress::new(Key::Escape));
        assert_eq!(rt.input(ZERO, escape.clone()).handled, handles_escape);
        rt.input(ZERO, PRESS);
        assert_eq!(rt.captured(), Some(1));
        assert!(rt.input(ZERO, escape).handled);
        assert_eq!(rt.captured(), None);
        assert_eq!(rt.focused(), Some(1));
        rt.input(ZERO, RELEASE);
        assert_eq!(rt.model().clicks, 0);
    }
}

#[test]
fn rejected_shortcut_does_not_leave_a_pressed_button_dark() {
    let mut rt = Runtime::new(Probe::default(), 100., 100.);
    rt.set_reduced_motion(true);
    rt.input(ZERO, PRESS);
    let pressed = rt.draw(ZERO);
    assert!(!rt.needs_frame());
    let reply = rt.input(ZERO, Event::Key(KeyPress::new(Key::Char('x'))));
    assert!(reply.handled && rt.take_error().is_some());
    assert_eq!(rt.captured(), None);
    let after = rt.draw(ZERO);
    assert_ne!(pressed, after, "button has the stale pressed color");
    assert!(reply.redraw);
}

#[test]
fn resizing_to_reveal_an_editor_keeps_typing_in_the_existing_field() {
    struct Field;
    impl App for Field {
        type Action = ();
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
        fn view(&self, ui: &mut Ui<()>) {
            ui.field(1, Rect::new(0., 0., 100., 40.), "", "Find");
            ui.editor(2, Rect::new(0., 100., 100., 200.), "", "Draft");
        }
    }
    let mut rt = Runtime::new(Field, 100., 80.);
    rt.input(ZERO, Event::Input(Input::Activate(1)));
    assert_eq!(rt.focused(), Some(1));
    rt.input(
        ZERO,
        Event::Resize {
            width: 100.,
            height: 160.,
        },
    );
    assert_eq!(rt.focused(), Some(1));
}
