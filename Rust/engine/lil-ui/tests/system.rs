use lil_ui::{
    App, ButtonFace, Control, Decoration, DrawOptions, Event, Input, Rect, Role, Runtime,
    SystemStyle, Ui, Widget, scene::Command,
};
use std::time::Duration;

struct Form(u32);

impl App for Form {
    type Action = u32;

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
    assert_eq!(rt.system_controls().widget(7), None);
    let frame = rt.draw_hosted(now, DrawOptions::default());
    assert!(text(&frame, "Compact") && text(&frame, "Clipped"));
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
