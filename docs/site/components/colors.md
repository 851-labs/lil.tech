# Colors

Use the window’s system colors to keep text, selections and backgrounds in sync with the user’s appearance settings.

## Usage

Read [`ui.system_style()`](/docs/api/lil-ui/Ui#method.system_style) inside `App::view`. This row pairs the selection background with its matching text color.

```rust
use lil_ui::{Align, Color, Rect, Ui};

pub fn selected_row<A>(ui: &mut Ui<A>, id: u32, row: Rect, title: &str) {
    let (fill, ink, size) = match ui.system_style() {
        Some(s) => (s.selection, s.selected_text, s.body),
        None => (Color::rgb(0x1766be), Color::rgb(0xffffff), 13.),
    };
    ui.fill(row, fill, 8.);
    ui.ellipsized_label(id, row.inset(6.), title, size, ink, false, Align::Left);
}
```

## Try it in UI Playground

From `Rust/` on macOS, open [Colors](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/appearance.rs). In **Semantic color inspector**, select **Separator** and compare its hex value and opacity with **Selected text**.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action colors
```

## Choose a color by role

| Use | [`SystemStyle`](/docs/api/lil-ui/SystemStyle) fields |
| --- | --- |
| Window, document and control backgrounds | `window`, `content`, `control` |
| Standard and supporting text | `text`, `secondary` |
| Dividers and keyboard focus rings | `separator`, `focus` |
| Selected row and its text | `selection`, `selected_text` |
| User’s chosen accent | `accent` |

Enable system colors with [`Window::system_style`](/docs/api/lil-ui/Window#method.system_style) or [`Window::unified_titlebar`](/docs/api/lil-ui/Window#method.unified_titlebar). A headless runtime starts with no system style, so the example supplies explicit colors. `SystemStyle::default()` has transparent colors and zero font sizes.

In **Text and backgrounds**, compare the main label and supporting text over the window, content and control backgrounds. Use `s.text` for the main label and `s.secondary` for supporting text.

## Selection and keyboard focus

In **Selection and keyboard focus**, click **First** and press Tab. The selection fill stays on **First** while the focus ring moves. For a [custom choice](/docs/components/custom), read selection from your model and focus from the painter’s `state.input.focused`.

## Opacity over light and dark

[`Color::opacity`](/docs/api/lil-scene/Color#method.opacity) multiplies the current alpha. Calling `.opacity(0.5)` on a 40% opaque separator gives 20% opacity. In **Opacity over light and dark**, compare how the same blue looks over white and black at 50% opacity.

```rust
use lil_ui::layout::{Track::Weight, row};
use lil_ui::{Color, Rect, Ui};

pub fn swatch<A>(ui: &mut Ui<A>, rect: Rect, blue: Color) {
    let [light, dark] = row(rect, 0., [Weight(1.); 2]);
    ui.fill(light, Color::rgb(0xffffff), 0.);
    ui.fill(dark, Color::rgb(0x000000), 0.);
    ui.fill(rect, blue.opacity(0.5), 0.);
}
```

## Mixing colors

Use [`Color::mix`](/docs/api/lil-scene/Color#method.mix) to blend all four channels. In **Mixing colors**, the first swatch shows the control background. Each swatch to the right adds more of the user’s accent color. Both `mix` and `opacity` clamp their factor to the range from zero to one.

```rust
use lil_ui::layout::{Track::Weight, row};
use lil_ui::{Rect, SystemStyle, Ui};

pub fn tints<A>(ui: &mut Ui<A>, area: Rect, s: SystemStyle) {
    let cells = row(area, 8., [Weight(1.); 5]);
    let amounts = [0., 0.05, 0.1, 0.2, 0.4];
    for (cell, amount) in cells.into_iter().zip(amounts) {
        ui.fill(cell, s.control.mix(s.accent, amount), 8.);
    }
}
```
