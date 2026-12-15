# Button

A button sends an action to your app when a user clicks it or activates it from the keyboard.

## Usage

```rust
use lil_ui::{ButtonStyle, Color, Rect, Ui};

#[derive(Clone, Copy)]
pub struct Add;

pub fn add_one(ui: &mut Ui<Add>, rect: Rect) {
    let style = ButtonStyle {
        fill: Color::rgb(0x5c4dce),
        bold: true,
        ..ButtonStyle::default()
    };
    ui.button(2, rect, "Add one", Add, style);
}
```

Call `add_one` from `App::view`. The [counter example](https://github.com/851-labs/lil.tech/blob/main/Rust/engine/lil-ui/examples/counter/main.rs) handles `Add` in `App::update` and displays the new count above the button.

## Identity and activation

Give each button a unique, nonzero `u32` ID. Keep it stable when the button moves so the runtime can track focus and pointer presses across layout changes.

Pressing the button captures the pointer. Dragging outside removes the pressed appearance. Drag back in and release to activate, or release outside to cancel.

Tab advances through enabled controls in declaration order. Shift+Tab moves backward. By default, Enter or Space activates the focused button once, even if the key repeats.

## Disabled state

Use `ui.button_enabled` with the same arguments and a final `enabled` boolean. A disabled button appears dimmed, skips keyboard focus and blocks clicks on controls underneath it.

## Native buttons

For a [macOS window](/docs/guides/macos) with system styling, call `ui.system_button(id, rect, Control::button(label, action), face)`. Choose `ButtonFace::Push` for a standard button or `ButtonFace::Prominent` for the primary action.

With `ButtonFace::Symbol("plus")`, the label becomes the tooltip and accessible name. A partially clipped button falls back to a labeled canvas button with the same ID and action.
