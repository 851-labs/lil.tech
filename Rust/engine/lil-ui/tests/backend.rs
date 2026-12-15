//! A window adapter can synchronize native editors with just the public API.
use lil_ui::scene::Command;
use lil_ui::{App, Color, Context, DrawOptions, Event, Input, Rect, Runtime, Scene, Ui};
use std::time::Duration;

struct Notebook {
    query: String,
}

impl App for Notebook {
    type Action = ();

    fn view(&self, ui: &mut Ui<()>) {
        let width = ui.bounds().w;
        ui.field(1, Rect::new(0., 0., width, 40.), &self.query, "Find");
        ui.editor(2, Rect::new(0., 40., width, 100.), "First draft", "Left");
        ui.editor_versioned(
            3,
            Rect::new(0., 140., width, 100.),
            "Second draft",
            "Right",
            4,
        );
    }

    fn event(&mut self, event: &Event, _: Context) -> bool {
        if let Event::Edit { id: 1, text } = event {
            self.query.clone_from(text);
            return true;
        }
        false
    }

    fn update(&mut self, _: ()) -> Result<(), String> {
        Ok(())
    }
}

const NOW: Duration = Duration::ZERO;

fn notebook() -> Runtime<Notebook> {
    Runtime::new(
        Notebook {
            query: "needle".into(),
        },
        240.,
        240.,
    )
}

fn lines(frame: &Scene) -> Vec<&str> {
    frame
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Text(t) => Some(t.text.as_str()),
            Command::Quad(_) | Command::Symbol { .. } => None,
        })
        .collect()
}

#[test]
fn a_host_can_change_editors_before_the_next_frame() {
    let mut rt = notebook();
    assert_eq!(rt.focused(), Some(2));
    let mounted = rt.native_editors();
    assert!(mounted.field.is_none());
    assert_eq!(mounted.document.unwrap().text, "First draft");
    rt.input(NOW, Event::Input(Input::Activate(3)));
    let doc = rt.native_editors().document.unwrap();
    assert_eq!((doc.id, doc.revision), (3, 4));
    assert_eq!(doc.placeholder, "Right");

    rt.input(NOW, Event::Input(Input::Activate(1)));
    rt.input(
        NOW,
        Event::Edit {
            id: 1,
            text: "needle 2".into(),
        },
    );
    rt.input(
        NOW,
        Event::Resize {
            width: 200.,
            height: 120.,
        },
    );
    let mounted = rt.native_editors();
    let search = mounted.field.unwrap();
    assert_eq!(search.text, "needle 2");
    assert_eq!(rt.focused(), Some(search.id));
    assert_eq!(search.bounds.w, rt.viewport().w);
    assert_eq!(
        mounted.document.unwrap().bounds,
        Rect::new(0., 40., 200., 80.)
    );
    assert_eq!(rt.statistics().frames, 0);
    assert!(rt.bounds(3).is_none());
    assert!(!rt.inspect().contains("needle"));
    assert!(!rt.inspect().contains("draft"));

    let native = rt.draw_with(
        NOW,
        DrawOptions {
            native_editors: true,
            paragraph: None,
        },
    );
    assert!(lines(&native).is_empty());
    assert_eq!(lines(&rt.draw(NOW)), ["needle 2", "First draft"]);
}

#[test]
fn the_unmounted_document_matches_the_system_text_view() {
    let mut rt = notebook();
    let draw = |rt: &mut Runtime<Notebook>| {
        rt.draw_hosted(
            NOW,
            DrawOptions {
                native_editors: true,
                paragraph: None,
            },
        )
    };
    let portable = draw(&mut rt);
    let style = lil_ui::SystemStyle {
        content: Color::rgb(0xffffff),
        text: Color::rgb(0x202020),
        body: 13.,
        ..Default::default()
    };
    rt.set_system_style(Some(style));
    for (mounted, other, label) in [(2, 3, "Second draft"), (3, 2, "First draft")] {
        rt.input(NOW, Event::Input(Input::Activate(mounted)));
        let frame = draw(&mut rt);
        assert_eq!(lines(&frame), ["needle", label]);
        assert!(frame.commands().iter().any(|cmd| matches!(cmd,
            Command::Quad(q) if Some(q.bounds) == rt.bounds(other) && q.fill == style.content)));
        assert!(frame.commands().iter().any(|cmd| matches!(cmd,
            Command::Text(t) if t.text == label && t.color == style.text && t.size == style.body)));
    }
    rt.input(NOW, Event::Input(Input::Activate(2)));
    rt.set_system_style(None);
    assert_eq!(draw(&mut rt), portable);
}

#[test]
fn paragraph_painters_see_only_the_text_the_host_needs_to_paint() {
    let mut rt = notebook();
    let mut calls = Vec::new();
    let frame = rt.draw_with(
        NOW,
        DrawOptions {
            native_editors: true,
            paragraph: Some(&mut |scene, bounds, text, _, color, _| {
                calls.push((bounds, text.to_owned()));
                // Even a painter that fills the window must stay inside the text area.
                scene.rect(scene.viewport(), color);
            }),
        },
    );
    assert_eq!(lines(&frame), ["needle"]);
    let content = Rect::new(20., 156., 200., 68.);
    assert_eq!(calls, [(content, "Second draft".to_owned())]);
    let Some(Command::Quad(last)) = frame.commands().last() else {
        panic!("missing paint")
    };
    assert_eq!(last.clip, content);
    assert_ne!(last.fill, Color::TRANSPARENT);
    assert_eq!(
        lines(&rt.draw(NOW)),
        ["needle", "First draft", "Second draft"]
    );
}

#[test]
fn portable_previews_fit_whole_lines_before_applying_the_parent_clip() {
    struct Draft(&'static str);

    impl App for Draft {
        type Action = ();

        fn view(&self, ui: &mut Ui<()>) {
            let bounds = ui.bounds();
            ui.with_clip(Rect::new(0., 20., bounds.w, bounds.h), |ui| {
                ui.editor(1, bounds, self.0, "Write");
            });
        }

        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
    }

    // Each 21.6 point line must fit between the two 16 point insets.
    for (h, count) in [(28., 0), (53., 0), (54., 1), (75., 1), (76., 2)] {
        let mut rt = Runtime::new(Draft("One\nTwo\nThree"), 200., h);
        let frame = rt.draw(NOW);
        assert_eq!(lines(&frame), ["One", "Two"][..count], "height {h}");
        if count > 0 {
            let Command::Text(first) = &frame.commands()[1] else {
                panic!("expected a line")
            };
            assert_eq!((first.bounds.x, first.bounds.y), (20., 16.));
            assert_eq!(first.clip.y, 20.);
        }
    }
    let mut empty = Runtime::new(Draft(""), 200., 45.);
    assert!(lines(&empty.draw(NOW)).is_empty());
    assert_eq!(
        empty.native_editors().document.unwrap().bounds,
        Rect::new(0., 20., 200., 25.)
    );
}

#[test]
fn an_appearance_change_rebuilds_once_and_preserves_the_editor() {
    let mut rt = notebook();
    rt.draw(NOW);
    let initial = rt.statistics().views;
    let focused = rt.focused();
    let dark = lil_ui::SystemStyle {
        dark: true,
        ..Default::default()
    };
    rt.set_system_style(Some(dark));
    assert!(rt.needs_frame());
    rt.draw(NOW);
    rt.set_system_style(Some(dark));
    assert!(!rt.needs_frame());
    assert_eq!(rt.statistics().views, initial + 1);
    assert_eq!(rt.focused(), focused);
    rt.set_system_style(None);
    assert_eq!(rt.statistics().views, initial + 2);
}
