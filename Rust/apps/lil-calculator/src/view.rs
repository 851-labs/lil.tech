//! The expression and the current entry share a right edge. The keypad
//! follows the same reading order for drawing, keyboard focus and accessibility.

use crate::model::{Calculator, Key};
use lil_ui::layout::{Grid, Track, column, row};
use lil_ui::{Align, ButtonStyle, Color, Rect, Ui};

mod macos;

const INK: Color = Color::rgb(0x163b39);
const PAPER: Color = Color::rgb(0xfffdf6);
const DISPLAY: Color = Color::rgb(0x123e3c);
const CASE: Color = Color::rgb(0xe9e6dd);

const KEYS: [(&str, Key); 19] = {
    use Key::*;
    [
        ("AC", Clear),
        ("±", Sign),
        ("%", Percent),
        ("÷", Divide),
        ("7", Digit(7)),
        ("8", Digit(8)),
        ("9", Digit(9)),
        ("×", Multiply),
        ("4", Digit(4)),
        ("5", Digit(5)),
        ("6", Digit(6)),
        ("−", Subtract),
        ("1", Digit(1)),
        ("2", Digit(2)),
        ("3", Digit(3)),
        ("+", Add),
        ("0", Digit(0)),
        (".", Decimal),
        ("=", Equals),
    ]
};

struct Face {
    erase: Rect,
    expression: Rect,
    result: Rect,
    case: Rect,
    grid: Grid,
    scale: f32,
}

impl Face {
    fn new(bounds: Rect) -> Self {
        Self::layout(bounds, 32., 24.)
    }

    fn layout(bounds: Rect, top: f32, header_height: f32) -> Self {
        use Track::{Fixed, Weight};
        let scale = (bounds.w / 340.).min(bounds.h / 474.).clamp(0.75, 1.6);
        let gap = (8. * scale).round();
        let edge = 2. * gap;
        let [_, header, result, case] = column(
            bounds,
            0.,
            [
                Fixed(top),
                Fixed((28. * scale).max(header_height)),
                Fixed(68. * scale),
                Weight(1.),
            ],
        );
        let inset = |r: Rect| Rect::new(r.x + edge, r.y, r.w - 2. * edge, r.h);
        let [erase, expression] = row(inset(header), gap, [Fixed(42. * scale), Weight(1.)]);
        Self {
            erase,
            expression,
            result: inset(result),
            case,
            grid: Grid::uniform(case.inset(edge), 4, 5, gap),
            scale,
        }
    }

    fn keys(&self) -> impl Iterator<Item = (u32, Rect, &'static str, Key)> + '_ {
        let mut slot = 0;
        KEYS.into_iter()
            .enumerate()
            .map(move |(index, (label, key))| {
                let span = if key == Key::Digit(0) { 2 } else { 1 };
                let rect = self
                    .grid
                    .span(slot % 4, slot / 4, span, 1)
                    .expect("key fits the grid");
                slot += span;
                (4 + index as u32, rect, label, key)
            })
    }
}

// The model emits only digits, spaces, a decimal point and arithmetic signs.
// Budget for a wide digit and let the expression shrink independently.
fn type_size(text: &str, bounds: Rect, preferred: f32) -> f32 {
    let ems: f32 = text
        .chars()
        .map(|c| match c {
            ' ' | '.' => 0.29,
            '0'..='9' => 0.64,
            _ => 0.78,
        })
        .sum();
    preferred.min(bounds.w / ems.max(1.)).min(bounds.h * 0.84)
}

pub fn view(model: &Calculator, ui: &mut Ui<Key>) {
    if let Some(style) = ui.system_style() {
        return macos::draw(model, ui, style);
    }
    let bounds = ui.bounds();
    let face = Face::new(bounds);
    let s = face.scale;
    ui.fill(bounds, DISPLAY, 0.);
    ui.fill(face.case, CASE, 0.);
    let history = model.expression();
    ui.label(
        1,
        face.expression,
        history,
        type_size(history, face.expression, 16. * s),
        Color::rgb(0xb9d6c8),
        false,
        Align::Right,
    );
    let value = model.display();
    ui.label(
        2,
        face.result,
        value,
        type_size(value, face.result, 55. * s),
        if value == "Error" {
            Color::rgb(0xffb08c)
        } else {
            PAPER
        },
        false,
        Align::Right,
    );
    ui.button(
        3,
        face.erase,
        "⌫",
        Key::Backspace,
        ButtonStyle {
            fill: Color::rgb(0x285653),
            text: PAPER,
            radius: 8. * s,
            size: 16. * s,
            bold: false,
            focus: Color::rgb(0xffcb82),
        },
    );

    for (id, rect, label, key) in face.keys() {
        use Key::*;
        let (fill, text, size, bold) = match key {
            Digit(_) | Decimal => (PAPER, INK, 24., false),
            Clear | Sign | Percent => (Color::rgb(0xccdbd1), INK, 18., true),
            Equals => (Color::rgb(0xc74622), PAPER, 27., true),
            _ if model.pending() == Some(key) => (Color::rgb(0xffcb82), INK, 27., true),
            _ => (Color::rgb(0x285653), PAPER, 27., false),
        };
        let radius = 12. * s;
        // The narrow lower edge stays outside the button's hit target.
        ui.fill(rect.translated(0., 2. * s), fill.mix(INK, 0.23), radius);
        ui.button(
            id,
            rect,
            label,
            key,
            ButtonStyle {
                fill,
                text,
                radius,
                size: size * s,
                bold,
                focus: Color::rgb(0x165cb7),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_buttons_fit_below_the_title_bar_at_every_supported_size() {
        for (w, h) in [
            (264., 370.),
            (340., 474.),
            (264., 612.),
            (618., 370.),
            (680., 948.),
        ] {
            let window = Rect::new(0., 0., w, h);
            let face = Face::new(window);
            let mut controls = vec![(3, face.erase, Key::Backspace)];
            for (id, rect, _, key) in face.keys() {
                assert!(rect.w >= 44. && rect.h >= 42.);
                assert!(rect.y >= 32. && rect.right() <= w && rect.bottom() <= h);
                for &(other, bounds, action) in &controls {
                    assert_ne!(id, other);
                    assert_ne!(key, action);
                    assert!(rect.intersection(bounds).is_none());
                }
                controls.push((id, rect, key));
            }
            assert_eq!(controls.len(), 20);
            let key = |k| {
                controls
                    .iter()
                    .find(|(_, _, action)| *action == k)
                    .unwrap()
                    .1
            };
            let zero = key(Key::Digit(0));
            assert_eq!(zero.x, key(Key::Digit(1)).x);
            assert!((zero.right() - key(Key::Digit(2)).right()).abs() < 0.01);
            assert!(face.erase.y >= 32. && face.erase.intersection(face.expression).is_none());
        }
    }

    #[test]
    fn long_values_and_history_fit_the_smallest_window() {
        let face = Face::new(Rect::new(0., 0., 264., 370.));
        let value = "-88888888888.8";
        let history = format!("{value} × {value} =");
        let large = type_size("0", face.result, 55.);
        let small = type_size(value, face.result, 55.);
        assert!(small >= 24. && small < large);
        assert!(type_size(&history, face.expression, 16.) >= 10.);
    }
}
