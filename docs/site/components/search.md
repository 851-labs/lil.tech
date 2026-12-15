# Search field

A search field lets users filter a list as they type or submit a query with Return.

## Usage

Pass the query from your model to [`Ui::search`](/docs/api/lil-ui/Ui#method.search). The placeholder doubles as the accessible name, so use it to describe what the field searches.

```rust
use lil_ui::{Event, Rect, Ui};

const SEARCH: u32 = 300;

pub fn place_search<A>(ui: &mut Ui<A>, rect: Rect, query: &str) {
    ui.search(SEARCH, rect, query, "Name or city");
}

pub fn edit_query(event: &Event, query: &mut String) -> bool {
    let Event::Edit { id: SEARCH, text } = event else {
        return false;
    };
    query.clone_from(text);
    true
}
```

Call `place_search` from `App::view`. Return `edit_query(event, &mut self.query)` from [`App::event`](/docs/api/lil-ui/App#method.event) for search edits. A `true` result rebuilds the view with the latest query. Clearing the field sends an empty string.

In a [system-styled macOS window](/docs/guides/macos), AppKit keeps the search field visible when focus moves to a result. If the field only partly fits its parent or the view has no system style, it uses a [text field](/docs/components/text-field) with the same ID and events.

## Try it in UI Playground

From `Rust/` on macOS, open [Search](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/text.rs). Type **park**, use the arrow keys to move between the two results, then press Return to focus the selected row.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action search
```

## Live results

Give each place a stable, nonzero ID. Match every word across the place name and city. An empty query returns all rows.

```rust
pub fn results(places: &[(u32, &str, &str)], query: &str) -> Vec<u32> {
    let query = query.to_lowercase();
    places
        .iter()
        .filter(|(_, name, city)| {
            let text = format!("{name} {city}").to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        })
        .map(|(id, _, _)| *id)
        .collect()
}
```

For `(302, "Forest Park", "Portland")`, both `park` and `portland park` return ID `302`. Use the returned IDs to draw the matching rows and move the selection.

## Empty results

Keep the field visible and offer a way to clear the filter. In `App::update`, handle `ShowAll` by clearing the query and rebuilding the list.

```rust
use lil_ui::{Align, ButtonStyle, Color, Rect, Ui};

#[derive(Clone, Copy)]
pub struct ShowAll;

pub fn empty_results(ui: &mut Ui<ShowAll>, message: Rect, clear: Rect) {
    let ink = Color::rgb(0x8993a4);
    let label = "No matching places";
    ui.label(307, message, label, 14., ink, true, Align::Center);
    ui.button(306, clear, "Show All", ShowAll, ButtonStyle::default());
}
```

## Keyboard selection

Pass the visible result IDs to this helper while the search field has focus. Up and Down wrap at the ends. Return uses the current selection, or the first match if filtering removed it. An empty list yields no selection.

```rust
use lil_ui::Key;

pub fn select(rows: &[u32], current: Option<u32>, key: Key) -> Option<u32> {
    let first = *rows.first()?;
    let at = rows.iter().position(|id| Some(*id) == current);
    match key {
        Key::Up => Some(rows[(at.unwrap_or(0) + rows.len() - 1) % rows.len()]),
        Key::Down => Some(rows[at.map_or(0, |i| (i + 1) % rows.len())]),
        Key::Enter => Some(at.map_or(first, |i| rows[i])),
        _ => current,
    }
}
```

A native field sends `Event::Submit(300)` on Return. Pass `Key::Enter` to `select` for this event and return the chosen ID once from [`App::take_focus`](/docs/api/lil-ui/App#method.take_focus). Escape arrives as a key event and can clear the query.

## Compact filter

In **Compact component filter**, type `text input` to see **Text Fields**, **Search** and **Text Editor**. Press Escape to clear the filter. Pass the matching names to the view. Separate labels show the total and the list without exposing the query through inspection.

```rust
use lil_ui::layout::{Track::*, column, row};
use lil_ui::{Align, Color, Rect, Ui};

pub fn compact<A>(ui: &mut Ui<A>, area: Rect, query: &str, names: &[&str]) {
    let [bar, line] = column(area, 8., [Fixed(32.), Weight(1.)]);
    let [field, total] = row(bar, 12., [Weight(1.), Fixed(124.)]);
    ui.search(3001, field, query, "Filter components");
    let count = names.len();
    let suffix = if count == 1 { "" } else { "s" };
    let label = format!("{count} component{suffix}");
    let ink = ui.system_style().map_or(Color::rgb(0x8993a4), |s| s.text);
    ui.label(308, total, label, 13., ink, false, Align::Right);
    let summary = if names.is_empty() {
        "No matching components".to_owned()
    } else {
        names.join("  ·  ")
    };
    ui.ellipsized_label(309, line, summary, 13., ink, false, Align::Left);
}
```

## API reference

| API | Use |
| --- | --- |
| [`Ui::search`](/docs/api/lil-ui/Ui#method.search) | Show the current query and placeholder. |
| [`Event::Edit`](/docs/api/lil-ui/Event#variant.Edit) | Receive the entire committed query. |
| [`Event::Submit`](/docs/api/lil-ui/Event#variant.Submit) | Confirm the selection on Return. |
| [`Runtime::field_value`](/docs/api/lil-ui/Runtime#method.field_value) | Read the stored query in a headless test. |
