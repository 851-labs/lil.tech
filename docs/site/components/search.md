# Search field

A search field lets users filter a list as they type or submit a query with Return.

## Usage

```rust
use lil_ui::{Event, Rect, Ui};

const SEARCH: u32 = 1;

pub fn folder_search<A>(ui: &mut Ui<A>, query: &str) {
    let field = Rect::new(12., 12., 240., 30.);
    ui.search(SEARCH, field, query, "Search this folder");
}

pub fn edit_query(event: &Event, query: &mut String) -> bool {
    let Event::Edit { id: SEARCH, text } = event else {
        return false;
    };
    query.clone_from(text);
    true
}
```

Call `folder_search(ui, &self.query)` from `App::view`. The placeholder doubles as the field’s accessible name. Use it to tell users which items they can search.

## Filter on edit

Call `edit_query(event, &mut self.query)` from `App::event`. When it returns `true`, filter the rows and return `true` to rebuild the view. Each edit contains the full committed query. Clearing the field sends an empty string, which you can use to restore the full list.

Keep the field’s ID stable as the results change. The runtime ignores edits for a field that has lost focus or left the view.

## Keyboard

Return sends `Event::Submit(SEARCH)`. Read the query you saved on the last edit. Escape, Up and Down arrive as key events, so your app can clear the filter or move the selection.

The [Files app](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-files/src/main.rs) selects the first result on Return. To focus the field on Command+F, it saves the search ID and returns it once from `App::take_focus`.

## Native appearance

Enable [system styling on macOS](/docs/guides/macos) with `Window::system_style` and keep the entire field inside the current clip. AppKit then keeps the search field mounted even when focus moves to a result. A partially clipped field or a portable view uses the standard single-line field with the same ID and events.
