# Context menu

A context menu offers actions from existing buttons when a user right-clicks a region of a macOS window.

## Usage

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

#[derive(Clone, Copy)]
pub struct Pin(pub u32);

pub fn pin_note(ui: &mut Ui<Pin>, slot: Rect, row: Rect, note_id: u32) {
    const PIN: u32 = 2;
    ui.system_button(
        PIN,
        slot,
        Control::button("Pin note", Pin(note_id)),
        ButtonFace::Symbol("pin"),
    );
    ui.context_item_for(note_id, row, PIN, Some("pin"));
}
```

Enable [system styling](/docs/guides/macos) with `Window::system_style`. Call `pin_note` once for the selected note. Pass the toolbar button’s bounds as `slot` and the selected note’s bounds as `row`. Choosing **Pin note** sends the same `Pin(note_id)` action as pressing the toolbar button.

## Target and owner

The target `PIN` identifies a visible [button](/docs/components/button). The menu uses its label and enabled state. A disabled button produces a disabled entry. A missing or fully clipped button produces no entry.

The owner `note_id` identifies the document. Use a stable, nonzero ID so that if the selection changes while the menu is open, the old entry cannot pin the new selection.

For a window command, use `ui.context_item(bounds, target, symbol)`. The [Notes app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/view/macos.rs) offers **New note** across the whole list this way.

## Menu regions

The current clip limits each region. When regions overlap, the menu includes all matching entries in declaration order. Pass `None` for a text-only entry. Without a system style, the button remains available and the runtime registers no menu entries.
