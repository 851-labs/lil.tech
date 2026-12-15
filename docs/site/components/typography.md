# Typography

Draw a line of text at the window’s preferred body or caption size and choose how it fits its rectangle.

## Usage

Read the window’s [system style](/docs/api/lil-ui/Ui#method.system_style) in `App::view`. Pair the body size with the main label and the caption size with a supporting note. The `bold` argument follows the text color.

```rust
use lil_ui::layout::{Track::Weight, column};
use lil_ui::{Align, Color, Rect, Ui};

pub fn sample<A>(ui: &mut Ui<A>, area: Rect, title: &str, note: &str) {
    let [top, bottom] = column(area, 4., [Weight(1.); 2]);
    let (ink, muted, body, caption) = match ui.system_style() {
        Some(s) => (s.text, s.secondary, s.body, s.caption),
        None => (Color::rgb(0xf2f3f6), Color::rgb(0xb4bac5), 14., 13.),
    };
    ui.label(631, top, title, body, ink, true, Align::Left);
    ui.label(632, bottom, note, caption, muted, false, Align::Left);
}
```

## Try it in UI Playground

From `Rust/` on macOS, open [Typography](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/appearance.rs). In **Text alignment**, switch between **Left**, **Center** and **Right** to move the title inside a fixed width. In **Regular and bold**, change the point size to compare how much room each weight needs.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action typography
```

## Labels and decorative text

Use a label for text a screen reader should announce. Give each visible label a unique, nonzero ID. Labels appear in [`Runtime::elements`](/docs/api/lil-ui/Runtime#method.elements) and skip keyboard focus.

| Style | Accessible label | Decorative text |
| --- | --- | --- |
| Standard | [`label`](/docs/api/lil-ui/Ui#method.label) | [`text`](/docs/api/lil-ui/Ui#method.text) |
| Monospaced | [`monospace_label`](/docs/api/lil-ui/Ui#method.monospace_label) | [`monospace`](/docs/api/lil-ui/Ui#method.monospace) |
| Shorten to fit | [`ellipsized_label`](/docs/api/lil-ui/Ui#method.ellipsized_label) | [`ellipsized_text`](/docs/api/lil-ui/Ui#method.ellipsized_text) |

## Monospaced and proportional text

In **Monospaced and proportional text**, both names have four letters. The letters in “Wren” take more space than those in “Iris” in the proportional font. With a fixed character width, the two prices start at the same position.

```rust
use lil_ui::layout::{Track::Weight, column};
use lil_ui::{Align, Color, Rect, Ui};

pub fn prices<A>(ui: &mut Ui<A>, area: Rect, ink: Color) {
    let [first, second] = column(area, 4., [Weight(1.); 2]);
    ui.monospace_label(634, first, "Iris  12.50", 16., ink, Align::Left);
    ui.monospace_label(647, second, "Wren  24.75", 16., ink, Align::Left);
}
```

For names of different lengths, use [separate columns](/docs/guides/layout) and align prices to the right.

## Truncating long filenames

In **Truncating long filenames**, compare **128 pt**, **192 pt** and **Full width**. The **Ellipsis** row adds a visible cue when the filename is too long. The full name remains available to accessibility and inspection.

```rust
use lil_ui::{Align, Color, Rect, Ui};

pub fn filename<A>(ui: &mut Ui<A>, line: Rect, ink: Color) {
    let name = "Golden Gate Bridge at sunset.heic";
    ui.ellipsized_label(633, line, name, 14., ink, false, Align::Left);
}
```

Lines are vertically centered. [`Align`](/docs/api/lil-ui/Align) positions each line horizontally within its original rectangle. Standard and monospaced labels show only the text that fits. If even the ellipsis is too wide, an ellipsized line stays blank.

## Unicode and emoji

In **Unicode and emoji**, paste a filename in another script or add an emoji. Pass the whole string to the renderer so it can measure the glyphs with the actual font. A byte count alone tells you little about the width of the line.
