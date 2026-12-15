use super::*;
use lil_ui::{Event, Input, Runtime};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;

fn click(rt: &mut Runtime<Calculator>, label: &str) {
    let b = rt
        .elements()
        .iter()
        .find(|e| e.label == label && e.id >= 3)
        .unwrap()
        .bounds;
    let (x, y) = (b.x + b.w * 0.5, b.y + b.h * 0.5);
    for input in [Input::Press { x, y }, Input::Release { x, y }] {
        assert!(rt.input(NOW, Event::Input(input)).handled);
    }
}

#[test]
fn the_keypad_keyboard_accessibility_and_script_produce_the_same_result() {
    for (width, height) in [(264., 370.), (340., 474.), (536.5, 704.25)] {
        let mut rt = Runtime::new(Calculator::default(), width, height);
        for label in ["1", "2", "+", "3", "="] {
            click(&mut rt, label);
        }
        assert_eq!(rt.model().display(), "15");

        for key in [
            Key::Escape,
            Key::Char('1'),
            Key::Char('2'),
            Key::Char('+'),
            Key::Char('3'),
            Key::Enter,
        ] {
            assert!(rt.input(NOW, Event::Key(KeyPress::new(key))).handled);
        }
        assert_eq!(rt.model().display(), "15");

        for id in [4, 16, 17, 19, 18, 22] {
            assert!(rt.input(NOW, Event::Input(Input::Activate(id))).handled);
        }
        assert_eq!(rt.model().display(), "15");

        for name in ["clear", "digit-1", "digit-2", "add", "digit-3", "equals"] {
            rt.command(NOW, name).unwrap();
        }
        assert_eq!(rt.model().display(), "15");
        assert!(rt.command(NOW, "missing").is_err());
        assert_eq!(rt.invoke(NOW, "equals", None).unwrap(), "18");
    }
}

#[test]
fn drag_off_does_nothing_and_space_activates_the_focused_key_once() {
    let mut rt = Runtime::new(Calculator::default(), 340., 474.);
    let r = rt.bounds(16).unwrap();
    rt.input(
        NOW,
        Event::Input(Input::Press {
            x: r.x + 2.,
            y: r.y + 2.,
        }),
    );
    rt.input(NOW, Event::Input(Input::Release { x: 0., y: 0. }));
    assert_eq!(rt.model().display(), "0");
    for repeated in [false, true] {
        rt.input(
            NOW,
            Event::Key(KeyPress {
                repeated,
                ..KeyPress::new(Key::Space)
            }),
        );
    }
    assert_eq!(rt.model().display(), "1");
    assert_eq!(rt.focused(), Some(16));
}

#[test]
fn shifted_keys_do_not_type_digits_and_command_shortcuts_pass_through() {
    let calc = Calculator::default();
    for (key, action) in [('=', Pad::Add), ('5', Pad::Percent), ('8', Pad::Multiply)] {
        let key = KeyPress {
            shift: true,
            ..KeyPress::new(Key::Char(key))
        };
        assert_eq!(calc.shortcut(key), Some(action));
        assert_eq!(
            calc.shortcut(KeyPress {
                command: true,
                ..key
            }),
            None
        );
    }
}

#[test]
fn holding_a_key_repeats_only_backspace() {
    let mut rt = Runtime::new(Calculator::default(), 340., 474.);
    click(&mut rt, "1");
    click(&mut rt, "2");
    let repeat = |key| {
        Event::Key(KeyPress {
            repeated: true,
            ..KeyPress::new(key)
        })
    };
    for key in [Key::Char('2'), Key::Char('+'), Key::Space, Key::Escape] {
        rt.input(NOW, repeat(key));
    }
    assert_eq!(rt.model().display(), "12");
    assert_eq!(rt.model().pending(), None);
    rt.input(NOW, repeat(Key::Backspace));
    assert_eq!(rt.model().display(), "1");
    for key in [Key::Char('+'), Key::Char('3'), Key::Enter] {
        rt.input(NOW, Event::Key(KeyPress::new(key)));
    }
    for key in [Key::Enter, Key::Char('='), Key::Space] {
        rt.input(NOW, repeat(key));
    }
    assert_eq!(rt.model().display(), "4");
}
