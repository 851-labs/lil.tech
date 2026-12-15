# Input and focus

Give each control a unique, nonzero ID and keep it stable to preserve keyboard focus and pointer capture across view changes.

## Focus search with Command-F

The [Settings app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/main.rs) lets you jump to search from the keyboard. Here a Find button and Command-F trigger the same action. Both request focus after the next view rebuild.

```rust
use lil_ui::layout::{Track::*, row};
use lil_ui::{App, ButtonStyle, Context, Event, Key, KeyPress, Runtime, Ui};
use std::time::Duration;

const SEARCH: u32 = 1;
const FIND: KeyPress = KeyPress {
    command: true,
    ..KeyPress::new(Key::Char('f'))
};

#[derive(Default)]
struct Search {
    query: String,
    focus: Option<u32>,
}

impl App for Search {
    type Action = ();

    fn view(&self, ui: &mut Ui<()>) {
        let [field, button] = row(ui.bounds(), 8., [Weight(1.), Fixed(72.)]);
        ui.field(SEARCH, field, &self.query, "Search settings");
        ui.button(2, button, "Find", (), ButtonStyle::default());
    }

    fn shortcut(&self, key: KeyPress) -> Option<()> {
        (key == FIND).then_some(())
    }

    fn update(&mut self, _: ()) -> Result<(), String> {
        self.focus = Some(SEARCH);
        Ok(())
    }

    fn take_focus(&mut self) -> Option<u32> {
        self.focus.take()
    }

    fn event(&mut self, event: &Event, _: Context) -> bool {
        if let Event::Edit { id: SEARCH, text } = event {
            self.query.clone_from(text);
            return true;
        }
        false
    }
}

fn main() {
    let mut rt = Runtime::new(Search::default(), 320., 36.);
    let now = Duration::ZERO;
    rt.input(now, Event::Key(FIND));
    assert_eq!(rt.focused(), Some(SEARCH));
    let edit = Event::Edit {
        id: SEARCH,
        text: "compact".into(),
    };
    rt.input(now, edit);
    rt.input(now, Event::Key(KeyPress::new(Key::Tab)));
    assert_eq!(rt.focused(), Some(2));
    assert_eq!(rt.model().query, "compact");
}
```

`Option::take` clears the request as soon as the runtime reads it. If `take_focus` always returned the field ID, a later rebuild could pull focus away from the button. The target must be visible and enabled. Focusing it leaves its action untouched.

## Follow a key press

1. `App::event` sees the key first. Return `true` to consume it and rebuild the view.
2. If the event passes through, `App::shortcut` can return an action. Comparing the entire `KeyPress` here excludes extra modifiers and automatic repeats.
3. Otherwise, Tab advances in declaration order and Shift-Tab goes backward. Both wrap and skip disabled controls. An initial, unmodified Space or Enter activates the focused button.

Read committed text from `Event::Edit`. Each edit carries the entire new string, including an empty string when the user clears the field. The runtime drops edits and submissions for a field that has lost focus.

## Cancel a pending click

A pointer press hits the topmost control. If enabled, it receives focus and captures the pointer. Moving outside removes the pressed appearance. Releasing over the original control activates it, even after leaving and returning. Escape cancels the pending click.

Use `Runtime::captured` and `Runtime::focused` to check these states independently. A disabled control still blocks a click on a control underneath it.
