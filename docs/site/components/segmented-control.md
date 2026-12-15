# Segmented control

A segmented control lets users choose one option from a row of equally sized segments.

## Usage

Pass [`Ui::segmented`](/docs/api/lil-ui/Ui#method.segmented) a rectangle, an array of choices and the selected **ID**. Each tuple contains a unique nonzero ID, a label and an action.

```rust
use lil_ui::{Align, Rect, Ui};

pub fn alignment(ui: &mut Ui<Align>, row: Rect, current: Align) {
    let choices = [
        (140, "Left", Align::Left),
        (141, "Center", Align::Center),
        (142, "Right", Align::Right),
    ];
    let selected = choices
        .iter()
        .find_map(|&(id, _, align)| (align == current).then_some(id));
    ui.segmented(row, choices, selected);
}
```

Choosing **Center** sends `Align::Center` to `App::update`. Save that value and use it for both the text alignment and `current` on the next draw. The selected ID becomes `Some(141)`.

Keep IDs stable if the options change order. The first ID also identifies the native group. Each segment gets an equal share of the width, so leave room for the longest label in every cell.

## Try it in UI Playground

From `Rust/` on macOS, open [Segmented Control](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/controls.rs). Compare the three alignment options. In **No selection**, choose a zoom level and press **Clear** to leave all five segments unselected.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action segments
```

## No selection

Pass `None` when there is no current choice. Here each segment sends `Some(id)` and a separate [button](/docs/components/button) sends `None`. The button is disabled until a segment is selected.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

pub fn zoom(ui: &mut Ui<Option<u32>>, slots: [Rect; 2], selected: Option<u32>) {
    let choices = [
        (143, "25%", Some(143)),
        (144, "50%", Some(144)),
        (145, "100%", Some(145)),
        (147, "150%", Some(147)),
        (148, "200%", Some(148)),
    ];
    ui.segmented(slots[0], choices, selected);
    let clear = Control::button("Clear", None).enabled(selected.is_some());
    ui.system_button(146, slots[1], clear, ButtonFace::Push);
}
```

The [motion playground](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-playground/src/view.rs) also passes `None` when a custom spring setting matches none of its presets.

## Disabled segments

Use [`Ui::segmented_controls`](/docs/api/lil-ui/Ui#method.segmented_controls) to disable individual options. Derive each [`Control::choice`](/docs/api/lil-ui/Control#method.choice) from one value so that at most one segment is selected.

```rust
use lil_ui::{Control, Rect, Ui};

pub fn formats(ui: &mut Ui<u32>, row: Rect, selected: u32, enabled: [bool; 3]) {
    let choice = |id, name, available| {
        let item = Control::choice(name, selected == id, id);
        (id, item.enabled(available))
    };
    let options = [
        choice(1073, "PNG", enabled[0]),
        choice(1074, "JPEG", enabled[1]),
        choice(1075, "TIFF", enabled[2]),
    ];
    ui.segmented_controls(row, options);
}
```

Start with `1073` and `[true, false, true]`. With **PNG** focused, Right Arrow skips **JPEG** and selects **TIFF**. In UI Playground, use the [switches](/docs/components/switch) to disable the selected format. Its selection stays visible until you choose another format. Tab skips a group with every segment disabled.

## Keyboard and focus

A [system-styled macOS window](/docs/guides/macos) presents the group as one native control. When part of it scrolls out of view, the segments keep their widths and only the visible area accepts clicks. Without a system style, the canvas draws individual [choices](/docs/api/lil-ui/Ui#method.choice) with the same selection and actions.

| Key | Native group | Canvas choices |
| --- | --- | --- |
| Tab or Shift+Tab | Focus the selected option if enabled, otherwise the first enabled option | Visit each visible, enabled option in order or reverse order |
| Left or Right Arrow | Select the next enabled segment in that direction, stopping at either end | Available to the app |
| Space or Enter | Activate the focused segment | Activate the focused choice |

Tab leaves the selected value unchanged. In a [headless test](/docs/guides/headless), inspect `Role::Choice` on each visible segment to check the selection.
