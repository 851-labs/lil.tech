# Text field

A text field lets users edit one line of text and submit it with Return.

## Usage

Pass the current value to [`Ui::field`](/docs/api/lil-ui/Ui#method.field) on every view. The placeholder appears when the value is empty and gives the field its accessible name.

```rust
use lil_ui::{Event, Rect, Ui};

const TITLE: u32 = 320;

pub fn title_field<A>(ui: &mut Ui<A>, rect: Rect, title: &str) {
    ui.field(TITLE, rect, title, "Title");
}

pub fn edit_title(event: &Event, title: &mut String) -> bool {
    let Event::Edit { id: TITLE, text } = event else {
        return false;
    };
    title.clone_from(text);
    true
}
```

Call `title_field` from `App::view`. In [`App::event`](/docs/api/lil-ui/App#method.event), return `edit_title(event, &mut self.title)` for title edits. The native editor waits for an input method to commit text before sending the whole value. Clearing the field sends an empty string.

Enable [`Window::system_style`](/docs/api/lil-ui/Window#method.system_style) or [`Window::unified_titlebar`](/docs/api/lil-ui/Window#method.unified_titlebar) to use the system content background, text color, focus ring and body size. Without a system style, `Ui::field` uses `ButtonStyle::default()` on the canvas.

In a [scrolling panel](/docs/guides/macos#scroll-under-a-fixed-header), pass the full field rectangle to `Ui::field`. Clipping a focused field hides part of the line without moving its baseline or resetting the selection.

## Try it in UI Playground

From `Rust/` on macOS, open [Text Fields](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/text.rs). Press Return in **Single-line text** to move to the rounded field. In **Numeric validation and focus ring**, enter `-42`, then add a letter to see the message change.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action fields
```

## Placeholder and character count

Keep the count in a separate label so it remains visible while the user types. Here `chars().count()` counts Unicode scalar values. Some emoji and accented letters contain several.

```rust
use lil_ui::{Align, Color, Rect, Ui};

pub fn counted<A>(ui: &mut Ui<A>, input: Rect, count: Rect, value: &str) {
    ui.field(3201, input, value, "Enter text");
    let total = value.chars().count();
    let suffix = if total == 1 { "" } else { "s" };
    let label = format!("{total} character{suffix}");
    let ink = ui
        .system_style()
        .map_or(Color::rgb(0x8993a4), |s| s.secondary);
    ui.label(322, count, label, 13., ink, false, Align::Left);
}
```

## Rounded corners and bold text

Pass a [`ButtonStyle`](/docs/api/lil-ui/ButtonStyle) to [`Ui::field_styled`](/docs/api/lil-ui/Ui#method.field_styled). Set the corner radius to half the field height for rounded ends. In a system-styled macOS window, the native editor keeps your text color, font size and bold weight while the field has focus. The canvas draws the background and focus ring.

```rust
use lil_ui::{ButtonStyle, Color, Rect, Ui};

pub fn styled<A>(ui: &mut Ui<A>, rect: Rect, value: &str) {
    let style = ButtonStyle {
        fill: Color::rgb(0x493660),
        text: Color::rgb(0xffdf95),
        radius: rect.h / 2.,
        size: 18.,
        bold: true,
        ..ButtonStyle::default()
    };
    ui.field_styled(321, rect, value, "Tag", style);
}
```

## Numeric validation

Store the raw string so users can finish typing a negative number. This example accepts an empty field or a signed 32-bit integer. Show a message alongside the focus ring so the error remains clear after focus moves.

```rust
use lil_ui::{Align, ButtonStyle, Color, Rect, Ui};

pub fn integer<A>(ui: &mut Ui<A>, input: Rect, status: Rect, text: &str) {
    let mut style = ButtonStyle::default();
    if let Some(s) = ui.system_style() {
        style.fill = s.content.mix(s.text, 0.06);
        style.text = s.text;
        style.size = s.body;
        style.focus = s.focus;
    }
    let message = if text.is_empty() {
        "Optional"
    } else if text.parse::<i32>().is_ok() {
        "Valid integer"
    } else {
        style.focus = ui.system_style().map_or(Color::rgb(0xff655a), |s| s.red);
        "Invalid integer"
    };
    ui.field_styled(3202, input, text, "Integer", style);
    let ink = ui.system_style().map_or(style.text, |s| s.secondary);
    ui.label(323, status, message, 13., ink, false, Align::Left);
}
```

## Move focus on Return

Return sends the focused field’s ID. Read the value saved on the last edit. In a two-field form, save the next ID and return `true` from the event handler. Return `self.focus.take()` from [`App::take_focus`](/docs/api/lil-ui/App#method.take_focus) to move focus once.

```rust
use lil_ui::Event;

pub fn advance(event: &Event, focus: &mut Option<u32>) -> bool {
    *focus = match event {
        Event::Submit(320) => Some(321),
        Event::Submit(321) => Some(320),
        _ => return false,
    };
    true
}
```

## API reference

| API | Use |
| --- | --- |
| [`Ui::field`](/docs/api/lil-ui/Ui#method.field) | Show a single line with the default style. |
| [`Ui::field_styled`](/docs/api/lil-ui/Ui#method.field_styled) | Set colors, corner radius and typography. |
| [`Event::Edit`](/docs/api/lil-ui/Event#variant.Edit) | Save the committed value for the next view. |
| [`Event::Submit`](/docs/api/lil-ui/Event#variant.Submit) | Act on Return in a focused field. |

Use a [search field](/docs/components/search) to filter results or a [text editor](/docs/components/editor) to accept line breaks.
