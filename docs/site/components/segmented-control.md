# Segmented control

A segmented control lets users choose one option from a row of equally sized segments.

## Usage

```rust
use lil_ui::{Rect, Ui};

#[derive(Clone, Copy, PartialEq)]
pub enum Theme {
    Ocean,
    Pine,
    Plum,
}

pub fn theme_picker(ui: &mut Ui<Theme>, rect: Rect, current: Theme) {
    let choices = [
        (11, "Ocean", Theme::Ocean),
        (12, "Pine", Theme::Pine),
        (13, "Plum", Theme::Plum),
    ];
    let selected = choices
        .iter()
        .find_map(|&(id, _, theme)| (theme == current).then_some(id));
    ui.segmented(rect, choices, selected);
}
```

## Selection

Each tuple contains a unique nonzero control ID, a label and an action. Pass the selected **ID** as `Some(id)`. For example, Pine is the second segment and its selection value is `Some(12)`.

Store the chosen theme in `App::update` and pass it back as `current` on the next view. Keep IDs stable if the options change order. The first ID also identifies the native group.

Pass `None` to leave every segment unselected. The [Playground app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-playground/src/view.rs) does this when a custom spring setting matches none of its presets.

## Keyboard and focus

In a [system-styled macOS window](/docs/guides/macos), a fully visible group has one Tab stop. Tab and Shift+Tab land on the selected segment, or the first segment if there is no selection. Moving focus alone leaves the value unchanged. Left and Right Arrow activate adjacent segments and stop at the ends.

In a portable view or a partially clipped group, each visible choice has its own Tab stop. Space or Enter activates the focused choice. The canvas adds a checkmark to the selected label.
