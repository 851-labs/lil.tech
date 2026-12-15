# Text editor

A text editor lets users write and revise multiline plain-text documents.

## Usage

```rust
use lil_ui::{Event, Ui};

const NOTE: u32 = 10;

pub fn note_editor<A>(ui: &mut Ui<A>, body: &str) {
    ui.editor(NOTE, ui.bounds().inset(12.), body, "Note body");
}

pub fn edit_note(event: &Event, body: &mut String) -> bool {
    let Event::Edit { id: NOTE, text } = event else {
        return false;
    };
    body.clone_from(text);
    true
}
```

Call `note_editor(ui, &self.body)` from `App::view`. The placeholder provides the accessible name. In `App::event`, return `edit_note(event, &mut self.body)` for document edits. Each edit carries the entire committed document, including line breaks.

## Replace a document

If a command can replace the text, use `ui.editor_versioned(id, rect, body, "Note body", revision)`. Start the `u64` revision at zero and increment it only for replacements from outside the editor. Keep it steady through typing, undo and resizing.

[Notes](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/model.rs) tracks two numbers. The note revision changes on every write, so a script can detect a stale copy. The editor revision changes only when a script replaces the text.

## Focus and undo

Give each document a stable, nonzero ID. When nothing has focus and the app makes no focus request, the runtime focuses the first newly added document.

On macOS, one document at a time owns the scrollable native text view and its undo history. The focused document takes priority, followed by the first visible document. With a single document, moving focus to a toolbar [button](/docs/components/button) preserves the insertion point and undo history.

Return inserts a line break. Use a [search field](/docs/components/search) for a query that submits on Return.
