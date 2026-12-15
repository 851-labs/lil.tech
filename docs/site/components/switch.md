# Switch

A switch lets users turn a setting on or off by clicking anywhere in its row.

## Usage

```rust
use lil_ui::{Rect, Ui};

#[derive(Clone, Copy)]
pub struct ChangedOnly;

pub fn changed_filter(ui: &mut Ui<ChangedOnly>, row: Rect, checked: bool) {
    ui.system_switch(4, row, "Changed only", checked, ChangedOnly);
}
```

Pass the current value from your model as `checked`. In `App::update`, handle `ChangedOnly` by flipping the filter with `self.changed_only = !self.changed_only`. Returning `Ok(())` rebuilds the view with the new value.

The [Settings app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/view/macos.rs) uses this switch to show only settings that differ from their defaults. Clearing the filters can also change the switch because the view reads the same model value.

## Layout

Pass the entire row as `row`. In a [system-styled window](/docs/guides/macos), the canvas draws the label and macOS places a switch at the right edge. Allow 64 points beyond the label for the switch and spacing. Long labels get an ellipsis.

Without a system style, or when the row is partially clipped, the canvas draws both parts. For explicit colors, use `ui.toggle` with the same arguments followed by a `ButtonStyle`. Its `focus` color also fills the track when the switch is on.

## Keyboard and inspection

The label and switch share one ID and one Tab stop. Space or Enter activates the focused switch. In a [headless test](/docs/guides/headless), check `Role::Toggle { checked: true }` on the element with ID `4` after turning the filter on.
