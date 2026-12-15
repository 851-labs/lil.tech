use super::{Calculator, Face, Key, type_size};
use lil_ui::{Align, ButtonFace, Control, SystemStyle, Tint, Ui};

pub(super) fn draw(model: &Calculator, ui: &mut Ui<Key>, style: SystemStyle) {
    let face = Face::layout(ui.bounds(), 10., 32.);
    ui.fill(ui.bounds(), style.window, 0.);
    let history = model.expression();
    ui.label(
        1,
        face.expression,
        history,
        type_size(history, face.expression, style.body * 1.25 * face.scale),
        style.secondary,
        false,
        Align::Right,
    );
    let value = model.display();
    ui.label(
        2,
        face.result,
        value,
        type_size(value, face.result, 54. * face.scale),
        if value == "Error" {
            style.red
        } else {
            style.text
        },
        false,
        Align::Right,
    );
    ui.system_button(
        3,
        face.erase,
        Control::button("Delete last digit", Key::Backspace),
        ButtonFace::Symbol("delete.left"),
    );
    for (id, rect, label, key) in face.keys() {
        use Key::*;
        let (size, tint) = match key {
            Digit(_) | Decimal => (24., Tint::Standard),
            Clear | Sign | Percent => (20., Tint::Gray),
            _ if model.pending() == Some(key) => (27., Tint::Accent),
            _ => (27., Tint::Orange),
        };
        ui.system_button(
            id,
            rect,
            Control::button(label, key),
            ButtonFace::Flexible(size * face.scale, tint),
        );
    }
    ui.context_item(face.result, 3, Some("delete.left"));
    ui.context_item(face.result, 4, Some("clear"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{Event, Input, Runtime, Widget};
    use std::time::Duration;

    #[test]
    fn keypad_ids_and_pending_operator_follow_the_same_calculation() {
        let mut rt = Runtime::new(Calculator::default(), 264., 370.);
        rt.set_system_style(Some(SystemStyle::default()));
        let click = |rt: &mut Runtime<Calculator>, id| {
            assert!(matches!(
                rt.system_controls().widget(id),
                Some(Widget::Button(_))
            ));
            assert!(
                rt.input(Duration::ZERO, Event::Input(Input::Activate(id)))
                    .handled
            );
        };
        for id in [16, 17, 19] {
            click(&mut rt, id);
        }
        assert!(matches!(
            rt.system_controls().widget(19),
            Some(Widget::Button(ButtonFace::Flexible(_, Tint::Accent)))
        ));
        for id in [18, 22] {
            click(&mut rt, id);
        }
        assert_eq!(rt.model().display(), "15");
    }
}
