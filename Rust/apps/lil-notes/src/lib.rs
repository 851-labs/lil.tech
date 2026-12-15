//! A session-only notebook. The native editor owns text composition and undo.
//! Explicit reads return "ID REVISION content", exactly the input for replacement.
#![forbid(unsafe_code)]

mod model;
mod view;

use lil_ui::{Action, App, Context, Event, Key, KeyPress, Ui};
pub use model::{Cmd, Note, Notes};

#[cfg(test)]
mod tests;

impl App for Notes {
    type Action = Cmd;
    const ACTIONS: &'static [Action<Cmd>] = &[
        Action::new("new-note", "Create an empty note", Cmd::New),
        Action::new("previous-note", "Select the previous note", Cmd::Previous),
        Action::new("next-note", "Select the next note", Cmd::Next),
        Action::new("pin-note", "Pin or unpin the selected note", Cmd::Pin),
        Action::new(
            "read-note",
            "Read the selected note as ID REVISION content",
            Cmd::Read,
        ),
        Action::text(
            "replace-note",
            "Replace the selected note with ID REVISION content",
            Cmd::Replace,
        ),
    ];

    fn update(&mut self, action: Cmd) -> Result<(), String> {
        self.change(action)
    }

    fn status(&self) -> String {
        self.summary()
    }

    fn take_focus(&mut self) -> Option<u32> {
        self.focus.take()
    }

    fn invoke(&mut self, action: Cmd, argument: Option<&str>) -> Result<String, String> {
        if matches!(action, Cmd::Read | Cmd::Replace) {
            return self.request(action, argument);
        }
        if argument.is_some() {
            return Err("Unexpected argument.".into());
        }
        self.update(action)?;
        Ok(self.status())
    }

    fn view(&self, ui: &mut Ui<Cmd>) {
        self.draw(ui);
    }

    fn shortcut(&self, key: KeyPress) -> Option<Cmd> {
        if !key.command || key.control || key.alt || key.repeated {
            return None;
        }
        match (key.key, key.shift) {
            (Key::Char('n'), false) => Some(Cmd::New),
            (Key::Char('['), false) => Some(Cmd::Previous),
            (Key::Char(']'), false) => Some(Cmd::Next),
            (Key::Char('p'), true) => Some(Cmd::Pin),
            _ => None,
        }
    }

    fn event(&mut self, event: &Event, cx: Context) -> bool {
        match event {
            Event::Edit { id, text } => self.edit(*id, text),
            Event::Scroll { x, y, delta } => self.scroll_list(cx.bounds, *x, *y, *delta),
            _ => false,
        }
    }
}
