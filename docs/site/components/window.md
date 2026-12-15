# Window

Set the title, initial size and title bar style before running your app.

## Usage

The [UI Playground entry point](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/main.rs) sets an initial size of 980 × 680 points. Pass the app model to [`Window::run`](/docs/api/lil-ui/Window#method.run) to start it.

```rust
use lil_ui::{App, Window};

pub fn open_playground(app: impl App) -> Result<(), String> {
    Window::new("UI Playground", 980., 680.)
        .unified_titlebar()
        .min_size(780., 570.)
        .run(app)
}
```

## Try it in UI Playground

From `Rust/` on macOS, open [Window](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages.rs). Choose **Standard** or **Unified** to compare the diagrams. Resize the actual window to see the dimensions change.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action window
```

Append `--size 780 570 --inspect` to check the layout at its minimum size without opening a window. Inspection uses the portable layout.

## Standard and unified title bars

[`system_style()`](/docs/api/lil-ui/Window#method.system_style) puts the system title bar above the content. [`unified_titlebar()`](/docs/api/lil-ui/Window#method.unified_titlebar) extends the content behind the window controls. Both supply [system colors](/docs/components/colors) and text sizes to the native view.

In a unified window, leave at least 84 × 44 points clear in the top-left corner for the close, minimize and zoom buttons. Unhandled presses in the top 52 points can drag the window. This layout keeps the rest of the top row available for a toolbar.

```rust
use lil_ui::Rect;
use lil_ui::layout::{Track::*, column, row};

pub fn unified_layout(bounds: Rect) -> (Rect, Rect) {
    let [header, body] = column(bounds, 0., [Fixed(52.), Weight(1.)]);
    let [_, toolbar] = row(header, 0., [Fixed(84.), Weight(1.)]);
    (toolbar, body)
}
```

## Resizing

Read `ui.bounds()` on each layout pass to get the current size in points. Each dimension passed to [`min_size`](/docs/api/lil-ui/Window#method.min_size) must be finite, at least one point and no larger than the corresponding initial dimension. The runtime validates the sizes before opening a window.

## Appearance and accessibility

Read [`SystemStyle`](/docs/api/lil-ui/SystemStyle) in `App::view` to respond to changes in appearance, contrast and transparency. For example, the playground uses `s.secondary` for the sidebar divider when `s.increase_contrast` is true. Otherwise it uses `s.separator`.

The runtime passes Reduce Motion separately to [`App::animate`](/docs/api/lil-ui/App#method.animate). See [Motion](/docs/guides/motion) for a spring that finishes immediately when this setting turns on.
