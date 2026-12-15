use lil_ui::scene::{Command, Quad};
use lil_ui::{
    Action, App, Color, Context, Control, Event, Input, Key, KeyPress, Rect, Role, Runtime, Ui,
};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;
const BASE: Color = Color::rgb(0x6688aa);
const TRACK: Rect = Rect::new(10., 4., 100., 36.);
const VISIBLE: Rect = Rect::new(20., 4., 32., 36.);

#[derive(Default)]
struct Lamp {
    lit: bool,
    locked: bool,
    consume_drag: bool,
}

impl App for Lamp {
    type Action = ();
    const ACTIONS: &'static [Action<()>] = &[Action::new("toggle", "Change light", ())];

    fn view(&self, ui: &mut Ui<()>) {
        let control = Control::toggle("Light", self.lit, ()).enabled(!self.locked);
        ui.with_clip(VISIBLE, |ui| {
            ui.custom(1, TRACK, control, |scene, state| {
                let border = if state.input.focused { 2. } else { 0. };
                let radius = if state.input.pressed { 3. } else { 10. };
                scene.quad(state.rect, state.background(BASE), radius, border, BASE);
            });
        });
    }

    fn update(&mut self, (): ()) -> Result<(), String> {
        self.lit = !self.lit;
        Ok(())
    }

    fn event(&mut self, event: &Event, _: Context) -> bool {
        self.consume_drag
            && matches!(
                event,
                Event::Input(Input::Move { pressed: true, .. } | Input::Release { .. })
            )
    }
}

fn paint(rt: &mut Runtime<Lamp>) -> Quad {
    let frame = rt.draw(NOW);
    let [Command::Quad(q)] = frame.commands() else {
        panic!("a custom toggle should only draw its own track");
    };
    assert_eq!((q.bounds, q.clip), (TRACK, VISIBLE));
    *q
}

#[test]
fn custom_paint_uses_current_input_and_keeps_original_geometry_when_clipped() {
    let mut rt = Runtime::new(Lamp::default(), 200., 50.);
    rt.set_reduced_motion(true);
    let initial = rt.statistics().views;
    assert_eq!(rt.bounds(1), Some(VISIBLE));
    assert_eq!(paint(&mut rt).fill, BASE);
    assert!(
        !rt.input(NOW, Event::Input(Input::Press { x: 12., y: 10. }))
            .handled
    );
    rt.input(
        NOW,
        Event::Input(Input::Move {
            x: 24.,
            y: 10.,
            pressed: false,
        }),
    );
    assert!(paint(&mut rt).fill.r > BASE.r);
    rt.input(NOW, Event::Input(Input::Press { x: 24., y: 10. }));
    let pressed = paint(&mut rt);
    assert!(pressed.fill.r < BASE.r);
    assert_eq!((pressed.radius, pressed.border), (3., 2.));
    rt.input(NOW, Event::Input(Input::Release { x: 90., y: 10. }));
    assert!(!rt.model().lit);
    assert_eq!(paint(&mut rt).radius, 10.);
    assert_eq!(rt.statistics().views, initial);
    assert!(!rt.needs_frame());
}

#[test]
fn an_app_drag_updates_the_captured_control_without_clicking_it() {
    let lamp = Lamp {
        consume_drag: true,
        ..Lamp::default()
    };
    let mut rt = Runtime::new(lamp, 200., 50.);
    rt.set_reduced_motion(true);
    let drag = |x| {
        Event::Input(Input::Move {
            x,
            y: 10.,
            pressed: true,
        })
    };

    // Without a captured control the app owns the whole gesture.
    rt.input(NOW, drag(24.));
    assert_eq!(paint(&mut rt).fill, BASE);
    rt.input(NOW, Event::Input(Input::Press { x: 24., y: 10. }));
    assert_eq!(paint(&mut rt).radius, 3.);
    for (x, radius) in [(VISIBLE.right(), 10.), (24., 3.)] {
        let reply = rt.input(NOW, drag(x));
        assert!(reply.handled && reply.redraw);
        assert_eq!(rt.captured(), Some(1));
        assert_eq!(paint(&mut rt).radius, radius);
    }
    rt.input(NOW, Event::Input(Input::Release { x: 24., y: 10. }));
    assert_eq!(rt.captured(), None);
    assert!(!rt.model().lit);
}

#[test]
fn custom_paint_shares_activation_and_accessibility_with_stock_controls() {
    let mut rt = Runtime::new(Lamp::default(), 200., 50.);
    assert_eq!(rt.elements()[0].label, "Light");
    rt.input(NOW, Event::Key(KeyPress::new(Key::Tab)));
    rt.input(NOW, Event::Key(KeyPress::new(Key::Space)));
    assert_eq!(rt.elements()[0].role, Role::Toggle { checked: true });
    assert!(rt.input(NOW, Event::Input(Input::Activate(1))).handled);
    assert!(!rt.model().lit);
    rt.command(NOW, "toggle").unwrap();
    assert!(rt.model().lit);

    let mut locked = Runtime::new(
        Lamp {
            locked: true,
            ..Lamp::default()
        },
        200.,
        50.,
    );
    assert!(paint(&mut locked).fill.a < 1.);
    assert!(!locked.input(NOW, Event::Input(Input::Activate(1))).handled);
    assert!(!locked.model().lit);
    assert_eq!(locked.focused(), None);
}
