use lil_ui::scene::Command;
use lil_ui::{
    Action, App, ButtonStyle, Context, Event, Input, Key, KeyPress, Rect, Role, Runtime, Ui, Window,
};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;
const LEFT: Rect = Rect::new(0., 0., 90., 40.);
const RIGHT: Rect = Rect::new(100., 0., 90., 40.);

#[test]
fn a_code_label_exposes_the_whole_line_and_omits_decorative_text() {
    use lil_ui::{Align, Color, scene::TextOverflow};
    const LINE: &str = "let value = 42;";
    struct Code;
    impl App for Code {
        type Action = ();
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
        fn view(&self, ui: &mut Ui<()>) {
            ui.monospace(LEFT, "// example", 14., Color::rgb(0), Align::Right);
            ui.monospace_label(1, RIGHT, LINE, 14., Color::rgb(0), Align::Left);
        }
    }
    let mut rt = Runtime::new(Code, 145., 40.);
    let frame = rt.draw(NOW);
    let [Command::Text(comment), Command::Text(code)] = frame.commands() else {
        panic!("expected a comment and a code label");
    };
    assert!(comment.monospace && code.monospace && !code.bold);
    assert_eq!((comment.align, code.align), (Align::Right, Align::Left));
    assert_eq!(code.overflow, TextOverflow::Clip);
    assert_eq!((code.bounds, code.clip.w), (RIGHT, 45.));
    assert_eq!(code.text, LINE);
    assert_eq!(rt.elements().len(), 1);
    assert_eq!(rt.elements()[0].role, Role::Label);
    assert_eq!(rt.elements()[0].bounds, code.clip);
    assert!(rt.inspect().contains(LINE) && !rt.inspect().contains("// example"));
    assert!(!rt.input(NOW, Event::Input(Input::Activate(1))).handled);
}

#[test]
fn a_truncated_label_has_one_drawing_command_and_its_full_accessible_name() {
    use lil_ui::{Align, Color, scene::TextOverflow};
    const NAME: &str = "東京 photos and family albums";
    struct Title;
    impl App for Title {
        type Action = ();
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
        fn view(&self, ui: &mut Ui<()>) {
            ui.ellipsized_label(1, LEFT, NAME, 16., Color::rgb(0), false, Align::Left);
        }
    }
    let mut rt = Runtime::new(Title, 60., 30.);
    let frame = rt.draw(NOW);
    let [Command::Text(text)] = frame.commands() else {
        panic!("expected a single label")
    };
    assert_eq!(text.text, NAME);
    assert_eq!(text.overflow, TextOverflow::Ellipsis);
    assert_eq!(text.bounds, LEFT);
    assert_eq!(text.clip, rt.elements()[0].bounds);
    assert_eq!(rt.elements()[0].label, NAME);
    assert!(!rt.input(NOW, Event::Input(Input::Activate(1))).handled);
}

#[derive(Clone, Copy)]
enum Change {
    Toggle,
    Disable,
    Swap,
    Clear,
    Focus,
}

#[derive(Default)]
struct Form {
    reversed: bool,
    checked: bool,
    disabled: bool,
    query: String,
    request: Option<u32>,
}

impl App for Form {
    type Action = Change;
    const ACTIONS: &'static [Action<Change>] = &[
        Action::new("disable", "Disable the first button", Change::Disable),
        Action::new("toggle", "Change the setting", Change::Toggle),
        Action::new("swap", "Move the first button", Change::Swap),
        Action::new("focus", "Focus the switch", Change::Focus),
    ];

    fn view(&self, ui: &mut Ui<Change>) {
        let style = ButtonStyle::default();
        let (a, b) = if self.reversed {
            (RIGHT, LEFT)
        } else {
            (LEFT, RIGHT)
        };
        ui.button_enabled(1, a, "Clear", Change::Clear, style, !self.disabled);
        ui.toggle(2, b, "On", self.checked, Change::Toggle, style);
        ui.with_clip(Rect::new(0., 50., 130., 30.), |ui| {
            ui.field(3, Rect::new(0., 50., 200., 40.), &self.query, "Search");
        });
    }

    fn update(&mut self, action: Change) -> Result<(), String> {
        match action {
            Change::Toggle => self.checked = !self.checked,
            Change::Disable => self.disabled = true,
            Change::Swap => self.reversed = !self.reversed,
            Change::Clear => self.query.clear(),
            Change::Focus => self.request = Some(2),
        }
        Ok(())
    }

    fn take_focus(&mut self) -> Option<u32> {
        self.request.take()
    }

    fn event(&mut self, event: &Event, _: Context) -> bool {
        if let Event::Edit { id: 3, text } = event {
            self.query.clone_from(text);
            return true;
        }
        false
    }
}

fn form() -> Runtime<Form> {
    Runtime::new(Form::default(), 200., 100.)
}

#[test]
fn a_hover_reuses_layout_and_the_last_frame_goes_idle() {
    let mut rt = form();
    let before = rt.draw(NOW);
    assert!(!rt.needs_frame());
    let hover = Event::Input(Input::Move {
        x: 12.,
        y: 20.,
        pressed: false,
    });
    assert!(rt.input(NOW, hover.clone()).redraw);
    assert!(rt.is_animating());
    let mid = rt.draw(Duration::from_millis(50));
    assert_ne!(before, mid);
    let after = rt.draw(Duration::from_secs(3));
    assert_ne!(mid, after);
    assert!(!rt.needs_frame());
    assert!(!rt.input(Duration::from_secs(4), hover).redraw);
    let stats = rt.statistics();
    assert_eq!((stats.views, stats.frames, stats.events), (1, 3, 2));
}

#[test]
fn disabling_a_moved_control_invalidates_old_input() {
    let mut rt = form();
    rt.input(NOW, Event::Input(Input::Press { x: 12., y: 4. }));
    rt.command(NOW, "swap").unwrap();
    assert_eq!(rt.bounds(1), Some(RIGHT));
    assert_eq!(rt.captured(), Some(1));
    assert_eq!(rt.focused(), Some(1));
    rt.command(NOW, "disable").unwrap();
    assert_eq!((rt.captured(), rt.focused()), (None, None));
    assert!(!rt.input(NOW, Event::Input(Input::Activate(1))).handled);
    assert!(
        !rt.input(NOW, Event::Input(Input::Release { x: 12., y: 4. }))
            .handled
    );
    assert!(!rt.model().checked);
    rt.input(NOW, Event::Key(KeyPress::new(Key::Tab)));
    assert_eq!(rt.focused(), Some(2));
    rt.input(NOW, Event::Key(KeyPress::new(Key::Enter)));
    assert_eq!(rt.elements()[1].role, Role::Toggle { checked: true });
}

#[test]
fn focus_is_applied_once_and_editor_events_cannot_jump_between_controls() {
    let mut rt = form();
    rt.command(NOW, "focus").unwrap();
    assert_eq!(rt.focused(), Some(2));
    assert!(!rt.model().checked);
    rt.input(NOW, Event::Key(KeyPress::new(Key::Tab)));
    let edit = |text: &str| Event::Edit {
        id: 3,
        text: text.to_owned(),
    };
    assert!(rt.input(NOW, edit("private")).handled);
    assert_eq!(rt.focused(), Some(3));
    assert!(!rt.inspect().contains("private"));
    rt.input(
        NOW,
        Event::Key(KeyPress {
            shift: true,
            ..KeyPress::new(Key::Tab)
        }),
    );
    assert_eq!(rt.focused(), Some(2));
    assert!(!rt.input(NOW, edit("delayed")).handled);
    assert_eq!(rt.model().query, "private");
    assert!(
        rt.command(NOW, "clear").is_err(),
        "unlisted UI action was exposed"
    );
    assert!(rt.invoke(NOW, "toggle", Some("true")).is_err());
    assert!(!rt.model().checked);
    rt.command(NOW, "toggle").unwrap();
    assert!(rt.model().checked);
}

#[test]
fn the_clip_is_shared_by_paint_accessibility_and_pointer_input() {
    let mut rt = form();
    let expected = Rect::new(0., 50., 130., 30.);
    assert_eq!(rt.bounds(3), Some(expected));
    assert!(
        rt.draw(NOW)
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, Command::Quad(q) if q.clip == expected && q.bounds.w == 200.))
    );
    for (x, y, hit) in [(129., 79., true), (130., 79., false), (8., 80., false)] {
        let event = Event::Input(Input::Press { x, y });
        assert_eq!(rt.input(NOW, event).handled, hit);
        assert_eq!(rt.captured(), hit.then_some(3));
    }
}

#[test]
fn unsupported_sizes_and_malformed_options_are_rejected_before_opening_a_window() {
    for args in [
        vec!["--size", "19", "24", "--inspect"],
        vec!["--size", "8193", "999", "--inspect"],
        vec!["--action"],
        vec!["--action", "missing", "--inspect"],
        vec!["--render", "3"],
        vec!["--size", "30", "--help"],
    ] {
        let result = Window::new("Form", 100., 80.)
            .min_size(20., 20.)
            .run_with(Form::default(), args.into_iter().map(String::from));
        assert!(result.is_err());
    }
}

#[test]
#[should_panic(expected = "unique, nonzero")]
fn a_duplicate_id_fails_when_declaring_the_view() {
    struct Duplicate;
    impl App for Duplicate {
        type Action = ();
        fn view(&self, ui: &mut Ui<()>) {
            for r in [LEFT, RIGHT] {
                ui.button(3, r, "Save", (), ButtonStyle::default());
            }
        }
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
    }
    Runtime::new(Duplicate, 200., 100.);
}
