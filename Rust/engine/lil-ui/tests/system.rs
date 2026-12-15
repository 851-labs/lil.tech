use lil_ui::{
    Action, App, ButtonFace, ButtonStyle, Color, Control, Decoration, DrawOptions, Event, Input,
    Key, KeyPress, Rect, Role, Runtime, SystemStyle, Ui, Widget, scene::Command,
};
use std::time::Duration;

struct Form(u32);

impl App for Form {
    type Action = u32;
    const ACTIONS: &'static [Action<u32>] = &[Action::new("blue", "Choose Blue", 2)];

    fn view(&self, ui: &mut Ui<u32>) {
        let row = |y| Rect::new(10., y, 200., 30.);
        ui.system_switch(1, row(0.), "Compact", self.0 == 1, 1);
        ui.segmented(row(35.), [(2, "Blue", 2), (3, "Red", 3)], Some(self.0));
        ui.search(4, row(70.), "unpublished", "Find");
        ui.system_button(5, row(105.), Control::button("Reset", 0), ButtonFace::Push);
        ui.context_item(row(0.), 5, None);
        ui.decorate(6, row(140.), Decoration::Glass);
        ui.with_clip(Rect::new(10., 180., 70., 30.), |ui| {
            ui.system_button(
                7,
                row(180.),
                Control::button("Clipped", 7),
                ButtonFace::Push,
            );
        });
        ui.custom(8, row(225.), Control::button("Custom", 8), |_, _| {});
    }

    fn update(&mut self, value: u32) -> Result<(), String> {
        self.0 = value;
        Ok(())
    }
}

fn text(scene: &lil_ui::Scene, label: &str) -> bool {
    scene
        .commands()
        .iter()
        .any(|cmd| matches!(cmd, Command::Text(t) if t.text == label))
}

#[test]
fn controls_keep_their_semantics_on_and_off_the_canvas() {
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Form(2), 220., 220.);
    assert_eq!(rt.system_controls().widget(2), None);
    let elements = rt.elements().to_vec();
    assert!(text(&rt.draw(now), "Reset"));
    rt.set_system_style(Some(SystemStyle {
        body: 13.,
        text: lil_ui::Color::rgb(0),
        ..Default::default()
    }));
    assert_eq!(rt.elements(), elements);
    assert_eq!(rt.system_controls().widget(1), Some(Widget::Switch));
    for id in [2, 3] {
        assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(2)));
    }
    assert_eq!(rt.system_controls().widget(4), Some(Widget::Search));
    assert_eq!(rt.field_value(4), Some("unpublished"));
    assert!(!rt.inspect().contains("unpublished"));
    assert_eq!(rt.system_controls().menu()[0].target, 5);
    assert_eq!(
        rt.system_controls().widget(7),
        Some(Widget::Button(ButtonFace::Push))
    );
    let clip = Rect::new(10., 180., 70., 30.);
    assert_eq!(rt.bounds(7), Some(clip));
    assert_eq!(rt.system_controls().clip(7), Some(clip));
    let (_, _, original) = rt.system_widgets().find(|(el, _, _)| el.id == 7).unwrap();
    assert_eq!(original, Rect::new(10., 180., 200., 30.));
    let frame = rt.draw_hosted(now, DrawOptions::default());
    assert!(text(&frame, "Compact") && !text(&frame, "Clipped"));
    assert!(!text(&frame, "Red") && !text(&frame, "Reset") && !text(&frame, "unpublished"));
    assert!(rt.input(now, Event::Input(Input::Activate(3))).handled);
    assert_eq!(rt.model().0, 3);
    assert_eq!(rt.focused(), Some(3));
    assert_eq!(rt.elements()[2].role, Role::Choice { selected: true });
    rt.set_system_style(None);
    assert_eq!(rt.focused(), Some(3));
    assert!(text(&rt.draw(now), "Reset"));
}

#[test]
fn fields_keep_their_canvas_appearance_while_editing() {
    struct Fields(ButtonStyle);
    impl App for Fields {
        type Action = ();
        fn view(&self, ui: &mut Ui<()>) {
            ui.field(1, Rect::new(0., 0., 200., 40.), "", "Placeholder");
            ui.field_styled(2, Rect::new(0., 50., 200., 40.), "Value", "Title", self.0);
        }
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
    }
    let custom = ButtonStyle {
        fill: Color::rgb(0x493660),
        text: Color::rgb(0xffdf95),
        size: 18.,
        bold: true,
        ..ButtonStyle::default()
    };
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Fields(custom), 200., 90.);
    rt.input(now, Event::Input(Input::Activate(1)));
    let portable = rt.draw(now);
    assert!(rt.native_editors().field.unwrap().field_style.is_none());
    for dark in [false, true] {
        let (white, black) = (Color::rgb(0xffffff), Color::rgb(0));
        let (content, ink) = if dark { (black, white) } else { (white, black) };
        rt.set_system_style(Some(SystemStyle {
            content,
            text: ink,
            body: 13.,
            dark,
            ..Default::default()
        }));
        for (id, label, fill, color, size) in [
            (1, "Placeholder", content, ink, 13.),
            (2, "Value", custom.fill, custom.text, custom.size),
        ] {
            rt.input(now, Event::Input(Input::Activate(id)));
            let field = rt.native_editors().field.unwrap();
            let style = field.field_style.unwrap();
            assert_eq!(
                (style.fill, style.text, style.size, style.bold),
                (fill, color, size, id == 2)
            );
            let tint = if id == 1 { color.opacity(0.55) } else { color };
            assert!(rt.draw(now).commands().iter().any(|cmd| matches!(cmd,
                Command::Text(t) if t.text == label && t.color == tint && t.size == size && t.bold == style.bold)));
        }
    }
    rt.input(now, Event::Input(Input::Activate(1)));
    rt.set_system_style(None);
    assert_eq!(rt.draw(now), portable);
}

#[test]
fn clipped_search_keeps_native_appearance_focus_and_full_layout_width() {
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Form(0), 180., 220.);
    let content = Color::rgb(0xffffff);
    rt.set_system_style(Some(SystemStyle {
        content,
        text: lil_ui::Color::rgb(0),
        body: 13.,
        ..Default::default()
    }));
    assert_eq!(rt.system_controls().widget(4), Some(Widget::Search));
    assert!(rt.input(now, Event::Input(Input::Activate(4))).handled);
    let field = rt.native_editors().field.unwrap();
    let bounds = field.bounds;
    assert_eq!(field.id, 4);
    let frame = rt.draw_hosted(
        now,
        DrawOptions {
            native_editors: true,
            paragraph: None,
        },
    );
    let background = frame.commands().iter().find_map(|cmd| match cmd {
        Command::Quad(q) if q.clip == bounds => Some(q.fill),
        _ => None,
    });
    assert_eq!(background, None);
    assert_eq!(bounds, Rect::new(10., 70., 170., 30.));
    let (_, _, original) = rt.system_widgets().find(|(el, _, _)| el.id == 4).unwrap();
    assert_eq!(original, Rect::new(10., 70., 200., 30.));
    assert!(!text(&frame, "unpublished"));
    rt.input(
        now,
        Event::Resize {
            width: 220.,
            height: 220.,
        },
    );
    assert_eq!(rt.system_controls().widget(4), Some(Widget::Search));
    assert_eq!(rt.focused(), Some(4));
    assert_eq!(rt.field_value(4), Some("unpublished"));
}

#[test]
fn reducing_transparency_retires_the_glass_background() {
    let mut rt = Runtime::new(Form(0), 220., 220.);
    rt.set_system_style(Some(SystemStyle::default()));
    assert_eq!(rt.system_controls().decorations().len(), 1);
    rt.set_system_style(Some(SystemStyle {
        reduce_transparency: true,
        ..Default::default()
    }));
    assert!(rt.system_controls().decorations().is_empty());
}

#[test]
fn a_hosted_group_has_one_tab_stop_that_follows_the_selection() {
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Form(3), 220., 220.);
    rt.set_system_style(Some(SystemStyle::default()));
    let tab = |rt: &mut Runtime<Form>, reverse, expected| {
        let key = KeyPress {
            shift: reverse,
            ..KeyPress::new(Key::Tab)
        };
        assert!(rt.input(now, Event::Key(key)).handled);
        assert_eq!(rt.focused(), Some(expected));
    };
    tab(&mut rt, false, 1);
    tab(&mut rt, false, 3);
    assert!(rt.input(now, Event::Key(KeyPress::new(Key::Space))).handled);
    assert_eq!(rt.model().0, 3);
    tab(&mut rt, false, 4);
    tab(&mut rt, true, 3);
    tab(&mut rt, true, 1);

    // AppKit sends the new member's ID when the user presses an arrow.
    assert!(rt.input(now, Event::Input(Input::Activate(3))).handled);
    rt.command(now, "blue").unwrap();
    assert_eq!(rt.focused(), Some(2));
    assert!(rt.input(now, Event::Key(KeyPress::new(Key::Enter))).handled);
    assert_eq!(rt.model().0, 2);
    tab(&mut rt, false, 4);
    tab(&mut rt, true, 2);
    assert!(rt.input(now, Event::Input(Input::Activate(3))).handled);
    assert_eq!((rt.focused(), rt.model().0), (Some(3), 3));
}

#[test]
fn an_unselected_hosted_group_starts_at_the_first_member_from_either_direction() {
    let mut rt = Runtime::new(Form(0), 220., 220.);
    rt.set_system_style(Some(SystemStyle::default()));
    for (reverse, expected) in [(false, 1), (false, 2), (false, 4), (true, 2)] {
        rt.input(Duration::ZERO, Event::Input(Input::Tab { reverse }));
        assert_eq!(rt.focused(), Some(expected));
        assert_eq!(rt.model().0, 0);
    }
    rt.input(Duration::ZERO, Event::Key(KeyPress::new(Key::Space)));
    assert_eq!(rt.model().0, 2);
}

#[test]
fn cancelled_or_rejected_segments_do_not_retarget_the_next_space() {
    struct Locked;
    impl App for Locked {
        type Action = u32;
        fn view(&self, ui: &mut Ui<u32>) {
            ui.segmented(ui.bounds(), [(10, "A", 10), (5, "B", 5)], Some(5));
        }
        fn update(&mut self, id: u32) -> Result<(), String> {
            if id == 5 {
                Ok(())
            } else {
                Err("locked".into())
            }
        }
    }
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Locked, 200., 30.);
    rt.set_system_style(Some(SystemStyle::default()));
    for reverse in [false, false, true] {
        rt.input(now, Event::Input(Input::Tab { reverse }));
        assert_eq!(rt.focused(), Some(5));
    }
    rt.input(now, Event::Input(Input::Press { x: 10., y: 10. }));
    assert_eq!(rt.captured(), Some(10));
    rt.input(now, Event::Input(Input::Cancel));
    assert_eq!(rt.focused(), Some(5));
    rt.input(now, Event::Input(Input::Activate(10)));
    assert_eq!(rt.take_error().as_deref(), Some("locked"));
    assert_eq!(rt.focused(), Some(5));
    assert!(rt.input(now, Event::Key(KeyPress::new(Key::Space))).handled);
    assert_eq!(rt.take_error(), None);
}

#[test]
fn clipped_native_choices_keep_a_single_tab_stop() {
    for (width, style) in [(220., None), (130., Some(SystemStyle::default()))] {
        let mut rt = Runtime::new(Form(3), width, 220.);
        rt.set_system_style(style);
        let stops: &[u32] = if style.is_some() {
            &[1, 3, 4]
        } else {
            &[1, 2, 3, 4]
        };
        for &expected in stops {
            rt.input(Duration::ZERO, Event::Input(Input::Tab { reverse: false }));
            assert_eq!(rt.focused(), Some(expected));
        }
    }
}

#[test]
fn only_canvas_controls_animate_their_hover_and_press() {
    let now = Duration::ZERO;
    let mut rt = Runtime::new(Form(2), 220., 260.);
    let hover = |y| {
        Event::Input(Input::Move {
            x: 20.,
            y,
            pressed: false,
        })
    };
    rt.input(now, hover(10.));
    assert!(rt.is_animating());
    rt.set_system_style(Some(SystemStyle::default()));
    assert!(!rt.is_animating(), "mounting must retire the old spring");
    for y in [10., 45., 80., 115., 190.] {
        rt.input(now, hover(y));
        rt.input(now, Event::Input(Input::Press { x: 20., y }));
        assert!(rt.captured().is_some());
        rt.draw_hosted(now, DrawOptions::default());
        assert!(!rt.needs_frame());
        rt.input(now, Event::Input(Input::Cancel));
    }
    rt.input(now, hover(235.));
    assert!(
        rt.is_animating(),
        "the custom control still draws on the canvas"
    );
    rt.input(now, Event::Input(Input::Cancel));
    assert!(!rt.is_animating());
}

#[test]
fn horizontal_clipping_preserves_segment_indices_without_exposing_invisible_actions() {
    struct Toolbar;
    impl App for Toolbar {
        type Action = ();
        fn view(&self, ui: &mut Ui<()>) {
            ui.with_clip(Rect::new(105., 4., 115., 48.), |ui| {
                ui.with_clip(Rect::new(80., 12., 120., 40.), |ui| {
                    ui.segmented(
                        Rect::new(0., 0., 300., 36.),
                        [(11, "One", ()), (12, "Two", ()), (13, "Three", ())],
                        Some(11),
                    );
                });
            });
        }
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
    }
    let mut rt = Runtime::new(Toolbar, 360., 80.);
    rt.set_system_style(Some(SystemStyle::default()));
    assert_eq!(rt.elements().len(), 1);
    assert_eq!(rt.bounds(12), Some(Rect::new(105., 12., 95., 24.)));
    let slots: Vec<_> = rt.system_widgets().collect();
    assert_eq!(slots.len(), 3);
    for (index, (el, widget, frame)) in slots.into_iter().enumerate() {
        assert_eq!(widget, Widget::Segment(11));
        assert_eq!(el.id, 11 + index as u32);
        assert_eq!(el.enabled, index == 1);
        assert_eq!(
            el.role,
            Role::Choice {
                selected: index == 0
            }
        );
        assert_eq!(frame, Rect::new(index as f32 * 100., 0., 100., 36.));
        assert_eq!(
            rt.system_controls().clip(el.id),
            Some(Rect::new(105., 12., 95., 40.))
        );
    }
    for id in [11, 13] {
        assert_eq!(rt.bounds(id), None);
        assert!(rt.system_controls().widget(id).is_none());
        assert!(
            !rt.input(Duration::ZERO, Event::Input(Input::Activate(id)))
                .handled
        );
    }
    rt.input(Duration::ZERO, Event::Input(Input::Tab { reverse: false }));
    assert_eq!(rt.focused(), Some(12));
}
