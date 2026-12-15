# Text editor

A text editor lets users write and revise multiline plain-text documents.

## Usage

Give each document a stable, nonzero ID when calling [`Ui::editor`](/docs/api/lil-ui/Ui#method.editor). The placeholder gives the editor its accessible name. Return inserts a new line.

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

Call `note_editor(ui, &self.body)` from `App::view`. In [`App::event`](/docs/api/lil-ui/App#method.event), return `edit_note(event, &mut self.body)` for document edits. Each edit carries the entire committed document, including line breaks.

When the editor sits in a [scrolling panel](/docs/guides/macos#scroll-under-a-fixed-header), give it the full document rectangle. AppKit clips the part behind the header. The visible lines keep their wrapping and selection while the editor moves.

## Try it in UI Playground

From `Rust/` on macOS, open [Text Editor](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/text.rs). In **Undoable replacement**, type a new line to enable **Restore sample**. Click it, then press Command+Z to recover your edit. The second draft in **Plain multiline text** stays unchanged.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action editor
```

## Undoable replacement

When a command replaces the text, increment the revision passed to [`Ui::editor_versioned`](/docs/api/lil-ui/Ui#method.editor_versioned). Start at zero. Typing, undo and resizing leave this revision alone. The native editor can then keep its selection and undo history between draws.

```rust
use lil_ui::{Rect, Ui};

#[derive(Default)]
pub struct Draft {
    pub text: String,
    revision: u64,
}

impl Draft {
    pub fn view<A>(&self, ui: &mut Ui<A>, rect: Rect) {
        ui.editor_versioned(10, rect, &self.text, "Note body", self.revision);
    }

    pub fn replace(&mut self, value: &str) {
        if self.text != value {
            value.clone_into(&mut self.text);
            self.revision += 1;
        }
    }
}
```

Call `draft.replace(original)` when the user restores the sample. For ordinary edits, pass `&mut draft.text` to `edit_note`. [Notes](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/model.rs) also tracks a separate revision for every write so a script can detect a stale copy.

## Word and line counts

Count from the committed string. Splitting on line breaks includes the empty line after a trailing Return. In this example a blank document has zero words and one line.

```rust
pub fn counts(text: &str) -> (usize, usize) {
    let words = text
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count();
    let lines = text.split('\n').count();
    (words, lines)
}
```

## Multiple documents

Use the document ID to route edits, even if the editor moves or the documents trade places.

```rust
use lil_ui::Event;

pub fn edit_pair(event: &Event, first: &mut String, second: &mut String) -> bool {
    match event {
        Event::Edit { id: 10, text } => first.clone_from(text),
        Event::Edit { id: 11, text } => second.clone_from(text),
        _ => return false,
    }
    true
}
```

When nothing has focus and the app makes no focus request, the runtime focuses the first newly added document. A late edit for a document that lost focus is ignored.

## Focus and undo

On macOS one document at a time owns the scrollable native text view and its undo history. The focused document takes priority, followed by the first visible document. With a single document, moving focus to a toolbar [button](/docs/components/button) preserves the insertion point and undo history.

Command+Z undoes a change. Shift+Command+Z redoes it. Command+V pastes plain text. For a value that submits on Return, use a [text field](/docs/components/text-field).

## API reference

| API | Use |
| --- | --- |
| [`Ui::editor`](/docs/api/lil-ui/Ui#method.editor) | Edit multiline text with a fixed revision of zero. |
| [`Ui::editor_versioned`](/docs/api/lil-ui/Ui#method.editor_versioned) | Signal an external replacement. |
| [`Runtime::editor_revision`](/docs/api/lil-ui/Runtime#method.editor_revision) | Check the revision supplied by the app. |
| [`Runtime::native_editors`](/docs/api/lil-ui/Runtime#method.native_editors) | Find the document the native host should display. |
