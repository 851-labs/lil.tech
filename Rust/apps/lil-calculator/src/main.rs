//! A desk calculator with the same operations on screen and in a headless session.

mod model;
#[cfg(test)]
mod tests;
mod view;

use lil_ui::{Action, App, Key, KeyPress, Ui, Window};
use model::{Calculator, Key as Pad};

fn main() -> Result<(), String> {
    Window::new("Calculator", 340., 474.)
        .system_style()
        .min_size(264., 370.)
        .run(Calculator::default())
}

impl App for Calculator {
    type Action = Pad;

    const ACTIONS: &'static [Action<Pad>] = &[
        Action::new("digit-0", "Enter 0", Pad::Digit(0)),
        Action::new("digit-1", "Enter 1", Pad::Digit(1)),
        Action::new("digit-2", "Enter 2", Pad::Digit(2)),
        Action::new("digit-3", "Enter 3", Pad::Digit(3)),
        Action::new("digit-4", "Enter 4", Pad::Digit(4)),
        Action::new("digit-5", "Enter 5", Pad::Digit(5)),
        Action::new("digit-6", "Enter 6", Pad::Digit(6)),
        Action::new("digit-7", "Enter 7", Pad::Digit(7)),
        Action::new("digit-8", "Enter 8", Pad::Digit(8)),
        Action::new("digit-9", "Enter 9", Pad::Digit(9)),
        Action::new("decimal", "Enter the decimal point", Pad::Decimal),
        Action::new("add", "Add the next entry", Pad::Add),
        Action::new("subtract", "Subtract the next entry", Pad::Subtract),
        Action::new("multiply", "Multiply by the next entry", Pad::Multiply),
        Action::new("divide", "Divide by the next entry", Pad::Divide),
        Action::new("percent", "Convert the entry to a percentage", Pad::Percent),
        Action::new("sign", "Change the sign", Pad::Sign),
        Action::new(
            "equals",
            "Evaluate or repeat the last operation",
            Pad::Equals,
        ),
        Action::new("backspace", "Erase the last digit", Pad::Backspace),
        Action::new("clear", "Clear the calculation", Pad::Clear),
    ];

    fn view(&self, ui: &mut Ui<Pad>) {
        view::view(self, ui);
    }

    fn update(&mut self, action: Pad) -> Result<(), String> {
        self.press(action);
        Ok(())
    }

    fn status(&self) -> String {
        self.display().to_owned()
    }

    fn shortcut(&self, key: KeyPress) -> Option<Pad> {
        use Key::*;
        if key.command || key.control || key.alt || (key.repeated && key.key != Backspace) {
            return None;
        }
        // A keyboard event may carry the unshifted key or the resulting symbol.
        Some(match key.key {
            Char('8') if key.shift => Pad::Multiply,
            Char('5') if key.shift => Pad::Percent,
            Char('=') if key.shift => Pad::Add,
            Char(c @ '0'..='9') if !key.shift => Pad::Digit(c as u8 - b'0'),
            Char('.' | ',') => Pad::Decimal,
            Char('+') => Pad::Add,
            Char('-' | '−') => Pad::Subtract,
            Char('*' | '×' | 'x') => Pad::Multiply,
            Char('/' | '÷') => Pad::Divide,
            Char('%') => Pad::Percent,
            Char('±') => Pad::Sign,
            Char('=') | Enter => Pad::Equals,
            Backspace => Pad::Backspace,
            Escape | Char('c' | 'C') => Pad::Clear,
            _ => return None,
        })
    }
}
