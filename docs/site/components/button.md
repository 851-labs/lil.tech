# Button

A button sends an action when someone clicks it or activates it from the keyboard.

## Usage

Use [`Ui::system_button`](/docs/api/lil-ui/Ui#method.system_button) in a [system-styled macOS window](/docs/guides/macos). Choose `Push` for a standard button or `Prominent` to highlight an action with the accent color.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

pub fn emphasis(ui: &mut Ui<bool>, rect: Rect, prominent: bool) {
    let (label, face) = if prominent {
        ("Make standard", ButtonFace::Prominent)
    } else {
        ("Make prominent", ButtonFace::Push)
    };
    let button = Control::button(label, !prominent);
    ui.system_button(100, rect, button, face);
}
```

Store the new boolean in `App::update` and pass it back as `prominent`. The title changes with the style. Keep the same unique, nonzero ID so the button retains focus.

## Try it in UI Playground

From `Rust/` on macOS, open [Buttons](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/controls.rs). Click **Make prominent** to give both buttons the accent color. Then click either one to return it to the standard style.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action buttons
```

## Symbol and tooltip

Set the [symbol](/docs/components/symbols) and label together. macOS uses the label as the tooltip and accessible name. If the symbol is unavailable, the button shows the title.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

pub fn favorite(ui: &mut Ui<bool>, slot: Rect, saved: bool) {
    let icon = if saved { "star.fill" } else { "star" };
    let label = if saved { "Unfavorite" } else { "Favorite" };
    let button = Control::button(label, !saved);
    ui.system_button(102, slot, button, ButtonFace::Symbol(icon));
}
```

## Disabled buttons

Drive [`Control::enabled`](/docs/api/lil-ui/Control#method.enabled) from the model. Here the [switch](/docs/components/switch) enables the button and pressing **Lock** disables it again. Both controls send the next value of `enabled`.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

pub fn lock(ui: &mut Ui<bool>, row: Rect, slot: Rect, enabled: bool) {
    ui.system_switch(1003, row, "Enable buttons", enabled, !enabled);
    let lock = Control::button("Lock", false).enabled(enabled);
    ui.system_button(103, slot, lock, ButtonFace::Push);
}
```

A disabled button appears dimmed, skips keyboard focus and blocks clicks on controls underneath it.

## Flexible buttons

[`ButtonFace::Flexible`](/docs/api/lil-ui/ButtonFace#variant.Flexible) fills the available height and uses equal-width digits. Set the font size in points and choose a [`Tint`](/docs/api/lil-ui/Tint). Reserve 56 points of height for this example so the button can expand.

```rust
use lil_ui::{ButtonFace, Control, Rect, Tint, Ui};

pub fn expand(ui: &mut Ui<bool>, area: Rect, expanded: bool) {
    let (label, h, size) = if expanded {
        ("Shrink", 56., 18.)
    } else {
        ("Expand", 32., 13.)
    };
    let button = Control::button(label, !expanded);
    let face = ButtonFace::Flexible(size, Tint::Orange);
    ui.system_button(106, Rect { h, ..area }, button, face);
}
```

## Canvas buttons

For custom colors, pass a [`ButtonStyle`](/docs/api/lil-ui/ButtonStyle) to [`Ui::button`](/docs/api/lil-ui/Ui#method.button). The [standalone example](https://github.com/851-labs/lil.tech/blob/main/Rust/engine/lil-ui/examples/counter/main.rs) pairs a bold label with a purple fill.

```rust
use lil_ui::{ButtonStyle, Color, Rect, Ui};

pub fn add_one(ui: &mut Ui<()>, rect: Rect) {
    let style = ButtonStyle {
        fill: Color::rgb(0x5c4dce),
        bold: true,
        ..ButtonStyle::default()
    };
    ui.button(2, rect, "Add one", (), style);
}
```

[`Ui::button_enabled`](/docs/api/lil-ui/Ui#method.button_enabled) adds a final `enabled` boolean. Without a system style, the canvas draws system buttons with the same ID, label and action.

## Pointer and keyboard

When a native button scrolls under a header, [clipping](/docs/api/lil-ui/Ui#method.with_clip) hides part of the button. Its size and appearance stay the same. Only the visible part accepts a click.

Pressing a canvas button captures the pointer. Drag outside and release to cancel, or return to the button before releasing to activate it.

Tab advances through enabled controls in declaration order. Shift+Tab moves backward. Enter or Space activates the focused button once, even if the key repeats. The [headless testing guide](/docs/guides/headless) covers both a canceled click and keyboard activation.
