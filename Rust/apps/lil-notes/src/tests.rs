use super::*;
use crate::view::{NEW, NEXT, PIN, PREVIOUS};
use lil_ui::{ButtonFace, Input, Rect, Role, Runtime, SystemStyle, Widget};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;

fn key(c: char) -> KeyPress {
    KeyPress {
        command: true,
        ..KeyPress::new(Key::Char(c))
    }
}

#[test]
fn controls_and_editor_fit_at_minimum_and_wide_sizes() {
    for (w, h) in [(558., 392.), (824., 544.), (1440., 900.)] {
        let mut runtime = Runtime::new(Notes::default(), w, h);
        for style in [None, Some(SystemStyle::default())] {
            runtime.set_system_style(style);
            let frame = runtime.draw(NOW);
            assert!(!frame.commands().is_empty());
            let viewport = Rect::new(0., 0., w, h);
            let mut bounds = Vec::new();
            for id in [NEW, PIN, PREVIOUS, NEXT, 103, 105, 107, 109, 102] {
                let r = runtime.bounds(id).expect("expected a visible control");
                assert!(style.is_some() || r.y >= 32.);
                assert!(r.w >= 38. && r.h >= 28.);
                assert_eq!(r.intersection(viewport), Some(r));
                for &other in &bounds {
                    assert!(
                        r.intersection(other).is_none(),
                        "overlap {r:?} and {other:?}"
                    );
                }
                bounds.push(r);
            }
            let editor = runtime.bounds(102).unwrap();
            assert!(editor.w > 290. && editor.h > 220.);
        }
    }
}

#[test]
fn system_controls_switch_editors_before_the_next_frame_without_disclosing_text() {
    let mut rt = Runtime::new(Notes::default(), 558., 392.);
    rt.set_system_style(Some(SystemStyle::default()));
    let click = |rt: &mut Runtime<Notes>, id| {
        assert!(matches!(
            rt.system_controls().widget(id),
            Some(Widget::Button(ButtonFace::Symbol(_)))
        ));
        assert!(rt.input(NOW, Event::Input(Input::Activate(id))).handled);
    };
    let edit = |id, text: &str| Event::Edit {
        id,
        text: text.into(),
    };
    click(&mut rt, NEW);
    assert_eq!(rt.focused(), Some(110));
    assert!(rt.input(NOW, edit(110, "秘密\nPrivate body")).handled);
    assert_eq!(rt.editor_revision(110), Some(0));
    click(&mut rt, NEXT);
    assert_eq!(rt.focused(), Some(102));
    assert!(!rt.input(NOW, edit(110, "delayed")).handled);
    click(&mut rt, PREVIOUS);
    let doc = rt.native_editors().document.unwrap();
    assert_eq!((doc.id, doc.text.as_str()), (110, "秘密\nPrivate body"));
    assert!(!rt.inspect().contains("秘密"));
    assert!(!rt.inspect().contains("Private body"));
    rt.invoke(NOW, "replace-note", Some("5 1 外部\nPrivate edit"))
        .unwrap();
    assert_eq!(rt.editor_revision(110), Some(2));
    click(&mut rt, PIN);
    assert_eq!(rt.focused(), Some(PIN));
    assert_eq!(rt.native_editors().document.unwrap().revision, 2);
    assert_eq!(
        rt.system_controls().widget(PIN),
        Some(Widget::Button(ButtonFace::Symbol("pin.slash")))
    );
    assert!(!rt.inspect().contains("Private edit"));
}

#[test]
fn pin_menu_tracks_the_selected_row_and_disappears_when_scrolled_away() {
    let mut rt = Runtime::new(Notes::default(), 558., 392.);
    rt.set_system_style(Some(SystemStyle::default()));
    let pin_menu = |rt: &Runtime<Notes>| {
        rt.system_controls()
            .menu()
            .iter()
            .find(|item| item.target == PIN)
            .map(|item| (item.owner, item.bounds))
    };
    // Creating a note changes the owner even when the row stays in place.
    let selected = rt.bounds(103).unwrap();
    assert_eq!(pin_menu(&rt), Some((102, selected)));
    rt.command(NOW, "new-note").unwrap();
    assert_eq!(pin_menu(&rt), Some((110, selected)));
    let scroll = |r: Rect| Event::Scroll {
        x: r.x + 1.,
        y: r.y + 1.,
        delta: 100.,
    };
    assert!(!rt.input(NOW, scroll(rt.bounds(NEW).unwrap())).handled);
    assert!(!rt.input(NOW, scroll(rt.bounds(110).unwrap())).handled);
    assert!(rt.input(NOW, scroll(selected)).handled);
    assert_eq!(pin_menu(&rt), None);
    assert_eq!(rt.system_controls().menu()[0].target, NEW);
    assert_eq!(rt.focused(), Some(110));
    assert!(rt.input(NOW, Event::Input(Input::Activate(105))).handled);
    assert_eq!(rt.focused(), Some(104));
    assert_eq!(pin_menu(&rt), Some((104, rt.bounds(105).unwrap())));
}

#[test]
fn the_sidebar_exposes_the_selection_without_disclosing_note_previews() {
    let mut rt = Runtime::new(Notes::default(), 824., 544.);
    rt.invoke(NOW, "replace-note", Some("1 0 Private title\nPrivate body"))
        .unwrap();
    for (id, label) in [(105, "Note 2"), (103, "Note 1")] {
        assert!(rt.input(NOW, Event::Input(Input::Activate(id))).handled);
        assert!(!rt.inspect().contains("Private"));
        let selected: Vec<_> = rt
            .elements()
            .iter()
            .filter(|el| el.role == Role::Choice { selected: true })
            .map(|el| (el.id, el.label.as_str()))
            .collect();
        assert_eq!(selected, [(id, label)]);
    }
}

#[test]
fn typing_switching_and_agent_commands_use_the_same_model() {
    let mut rt = Runtime::new(Notes::default(), 824., 544.);
    rt.input(NOW, Event::Input(Input::Activate(NEW)));
    let id = rt.model().read().id;
    assert_eq!(id, 5);
    let editor = rt.model().entries[rt.model().selected].editor_id();
    assert_eq!(rt.focused(), Some(editor));
    rt.input(
        NOW,
        Event::Edit {
            id: editor,
            text: "My notes\n☕".into(),
        },
    );
    assert_eq!(rt.model().read().text, "My notes\n☕");
    rt.input(NOW, Event::Key(key(']')));
    assert_eq!(rt.model().read().id, 1);
    rt.input(
        NOW,
        Event::Edit {
            id: editor,
            text: "delayed".into(),
        },
    );
    rt.command(NOW, "previous-note").unwrap();
    assert_eq!(rt.model().read().text, "My notes\n☕");
    assert_eq!(rt.model().read().revision, 1);
    rt.input(NOW, Event::Input(Input::Activate(PIN)));
    assert!(rt.model().entries[0].pinned);
    rt.input(NOW, Event::Input(Input::Activate(103)));
    assert_eq!(rt.model().read().id, 1);
}

#[test]
fn only_explicit_read_can_return_notebook_text() {
    let mut app = Notes::default();
    assert!(
        app.invoke(Cmd::Read, None)
            .unwrap()
            .starts_with("1 0 Photo walk\n")
    );
    let status = app
        .invoke(Cmd::Replace, Some("1 0  first\nsecond "))
        .unwrap();
    assert_eq!(status, "notes=4 selected=1 revision=1");
    assert!(app.invoke(Cmd::Replace, Some("1 0 stale")).is_err());
    assert_eq!(app.invoke(Cmd::Read, None).unwrap(), "1 1  first\nsecond ");
    assert!(app.invoke(Cmd::New, Some("unexpected")).is_err());
    assert_eq!(app.status(), status);
}

#[test]
fn named_commands_respect_revisions_and_hide_text_from_inspection() {
    let mut rt = Runtime::new(Notes::default(), 824., 544.);
    let editor = rt.focused();
    assert_eq!(editor, Some(102));
    let payload = "1 0 First private line\nSecond private line";
    let status = rt.invoke(NOW, "replace-note", Some(payload)).unwrap();
    assert_eq!(status, "notes=4 selected=1 revision=1");
    assert!(!rt.inspect().contains("private line"));
    assert_eq!(rt.focused(), editor);
    assert!(rt.invoke(NOW, "replace-note", Some(payload)).is_err());
    assert_eq!(
        rt.invoke(NOW, "read-note", None).unwrap(),
        "1 1 First private line\nSecond private line"
    );
    assert!(rt.invoke(NOW, "replace-note", None).is_err());
    assert!(rt.invoke(NOW, "read-note", Some("")).is_err());
    assert!(rt.invoke(NOW, "new-note", Some("")).is_err());
    assert_eq!(rt.model().status(), status);
}

#[test]
fn keyboard_shortcuts_leave_text_editing_to_the_native_view() {
    let app = Notes::default();
    assert_eq!(app.shortcut(key('n')), Some(Cmd::New));
    assert_eq!(app.shortcut(key('[')), Some(Cmd::Previous));
    assert_eq!(app.shortcut(key(']')), Some(Cmd::Next));
    assert_eq!(
        app.shortcut(KeyPress {
            shift: true,
            ..key('p')
        }),
        Some(Cmd::Pin)
    );
    assert_eq!(
        app.shortcut(KeyPress {
            repeated: true,
            ..key('n')
        }),
        None
    );
    for c in ['a', 'c', 'v', 'x', 'z', 'q'] {
        assert_eq!(app.shortcut(key(c)), None);
    }
    assert_eq!(app.shortcut(KeyPress::new(Key::Char('n'))), None);
}

#[test]
fn scrolling_the_sidebar_preserves_the_selected_document() {
    let mut app = Notes::default();
    for _ in 0..10 {
        app.update(Cmd::New).unwrap();
    }
    let id = app.read().id;
    let bounds = Rect::new(0., 0., 558., 392.);
    assert!(!app.scroll_list(bounds, 400., 150., 200.));
    assert!(app.scroll_list(bounds, 50., 150., 200.));
    assert_eq!(app.read().id, id);
    assert!(app.scroll.is_some());
    app.update(Cmd::Next).unwrap();
    assert!(app.scroll.is_none());
}

#[test]
fn private_titles_are_measured_by_the_renderer_without_publishing_the_text() {
    use lil_ui::scene::{Command, TextOverflow};

    let title = "旅のしおり 📷 写真を撮りに行こう。 👨‍👧‍👧";
    let mut rt = Runtime::new(Notes::default(), 558., 392.);
    rt.invoke(NOW, "replace-note", Some(&format!("1 0 {title}")))
        .unwrap();
    rt.command(NOW, "pin-note").unwrap();
    let frame = rt.draw(NOW);
    assert!(frame.commands().iter().any(|command| {
        matches!(command, Command::Text(t) if t.text == title && t.overflow == TextOverflow::Ellipsis)
    }));
    assert!(!rt.inspect().contains("旅のしおり"));
    assert!(!rt.model().status().contains("旅のしおり"));
}
