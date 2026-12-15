use lil_ui::layout::{
    Track::{Fixed, Weight},
    column,
};
use lil_ui::{Action, Align::Center, App, ButtonStyle, Color, Key, KeyPress, Ui, Window};

const ADD_BUTTON: u32 = 2;

struct Counter(u32);

#[derive(Clone, Copy)]
struct Add;

impl App for Counter {
    type Action = Add;
    const ACTIONS: &'static [Action<Add>] = &[Action::new("add", "Add one", Add)];

    fn update(&mut self, _: Add) -> Result<(), String> {
        self.0 = self.0.checked_add(1).ok_or("Counter is full")?;
        Ok(())
    }

    fn status(&self) -> String {
        self.0.to_string()
    }

    fn shortcut(&self, key: KeyPress) -> Option<Add> {
        (key == KeyPress::new(Key::Space)).then_some(Add)
    }

    fn view(&self, ui: &mut Ui<Add>) {
        let bounds = ui.bounds();
        ui.fill(bounds, Color::rgb(0x141823), 0.);
        let [count, button, hint] =
            column(bounds.inset(28.), 8., [Weight(1.), Fixed(48.), Fixed(24.)]);

        let value = self.status();
        let size = (count.w / value.len() as f32).min(count.h * 0.8).min(68.);
        ui.label(1, count, value, size, Color::rgb(0xf4f7fa), true, Center);

        let style = ButtonStyle {
            fill: Color::rgb(0x5c4dce),
            bold: true,
            ..ButtonStyle::default()
        };
        ui.button(ADD_BUTTON, button, "Add one", Add, style);

        let muted = Color::rgb(0xadb6ce);
        ui.label(3, hint, "Or press Space", 13., muted, false, Center);
    }
}

fn main() -> Result<(), String> {
    Window::new("Counter", 320., 272.)
        .min_size(240., 232.)
        .run(Counter(0))
}

#[cfg(test)]
mod tests;
