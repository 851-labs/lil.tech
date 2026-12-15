# Switch

A switch lets users turn a setting on or off by clicking anywhere in its row.

## Usage

Pass [`Ui::system_switch`](/docs/api/lil-ui/Ui#method.system_switch) the current value and an action that changes it. These switches send the index of the setting to toggle.

```rust
use lil_ui::{Rect, Ui};

pub fn text_options(ui: &mut Ui<usize>, rows: [Rect; 2], values: [bool; 2]) {
    ui.system_switch(120, rows[0], "Bold text", values[0], 0);
    ui.system_switch(121, rows[1], "Large text", values[1], 1);
}
```

Start with `[false, true]` for large text at regular weight. In `App::update`, apply `self.values[index] = !self.values[index]`. Read the same values when drawing the text so size and weight change independently.

## Try it in UI Playground

From `Rust/` on macOS, open [Switches](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/controls.rs). Click the **Bold text** label and then the **Large text** switch. Watch the sample text change after each click.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action switches
```

## Disabled switches

Pass a [`Control::toggle`](/docs/api/lil-ui/Control#method.toggle) to [`Ui::system_switch_control`](/docs/api/lil-ui/Ui#method.system_switch_control) to set availability separately from the current value. Here **Allow changes** controls whether the two grid settings are editable.

```rust
use lil_ui::{Control, Rect, Ui};

pub fn grid(ui: &mut Ui<usize>, rows: [Rect; 3], values: [bool; 3]) {
    let [show, snap, editable] = values;
    let grid = Control::toggle("Show grid", show, 0).enabled(editable);
    let snap = Control::toggle("Snap to grid", snap, 1).enabled(editable);
    ui.system_switch_control(128, rows[0], grid);
    ui.system_switch_control(129, rows[1], snap);
    ui.system_switch(122, rows[2], "Allow changes", editable, 2);
}
```

Start with `[false, true, false]` to see both disabled states. Turning off **Allow changes** preserves the grid settings. Disabled switches ignore clicks and skip keyboard focus.

## Row layout

Pass the whole row as the switch rectangle. In a [system-styled window](/docs/guides/macos), the canvas draws the label and macOS places the switch at the right edge. Allow 64 points beyond the label for the switch and spacing. Long labels get an ellipsis. The full name remains available for accessibility.

When a row scrolls under a header, the label and native switch move together. [Clip the row](/docs/api/lil-ui/Ui#method.with_clip) to the scrolling area so only its visible portion accepts clicks.

## Canvas colors

For custom colors, pass a [`ButtonStyle`](/docs/api/lil-ui/ButtonStyle) to [`Ui::toggle`](/docs/api/lil-ui/Ui#method.toggle). The `focus` color fills the track when the switch is on.

```rust
use lil_ui::{ButtonStyle, Color, Rect, Ui};

pub fn compact(ui: &mut Ui<bool>, row: Rect, checked: bool) {
    let style = ButtonStyle {
        focus: Color::rgb(0x68dca9),
        ..ButtonStyle::default()
    };
    ui.toggle(20, row, "Compact spacing", checked, !checked, style);
}
```

Without a system style, the canvas draws both the label and the switch.

## Keyboard and inspection

The label and switch share one ID and, when enabled, one Tab stop. Space or Enter activates the focused switch. In a [headless test](/docs/guides/headless), check `Role::Toggle { checked: true }` on element `120` after turning on bold text.

The [Settings app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/view/macos.rs) uses the same pattern for **Changed only**. Clearing the filters updates the switch through the model.
