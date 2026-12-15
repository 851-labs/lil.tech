# Native macOS

Build a preferences window that stacks a native switch and a reset button when space gets tight.

## Try the Settings app

On a Mac with macOS 14 or later, Xcode and a Metal device, run this command from `Rust/`.

```sh
cargo run --offline --locked -p lil-settings -- --live-cli
```

Search for **compact**, turn on **Compact spacing**, then enter `toggle-compact` in the terminal. The [switch](/docs/components/switch) should turn off and keep focus. Below 620 points the sidebar disappears. Both layouts reuse the search field’s ID and value.

## Make room for both controls

In a [project with lil-ui](/docs/first-app) and its default features, put this in `src/main.rs`. The action carries the next value of `compact`. Reset always sends `false`.

```rust
use lil_ui::layout::{Track::*, column, row};
use lil_ui::{App, ButtonFace, Color, Control, Ui, Window};

struct Preferences {
    compact: bool,
}

impl App for Preferences {
    type Action = bool;

    fn update(&mut self, compact: bool) -> Result<(), String> {
        self.compact = compact;
        Ok(())
    }

    fn view(&self, ui: &mut Ui<bool>) {
        let bounds = ui.bounds();
        let background = ui.system_style().map_or(Color::rgb(0x141823), |s| s.window);
        ui.fill(bounds, background, 0.);

        let area = bounds.inset(16.);
        let gap = if self.compact { 6. } else { 16. };
        let [switch, reset] = if area.w >= 304. {
            let [_, line, _] = column(area, 0., [Weight(1.), Fixed(32.), Weight(1.)]);
            row(line, gap, [Weight(1.), Fixed(92.)])
        } else {
            column(area, gap, [Fixed(32.); 2])
        };

        ui.system_switch(1, switch, "Compact spacing", self.compact, !self.compact);
        let button = Control::button("Reset", false).enabled(self.compact);
        ui.system_button(2, reset, button, ButtonFace::Push);
    }
}

fn main() -> Result<(), String> {
    Window::new("Preferences", 420., 112.)
        .system_style()
        .min_size(248., 112.)
        .run(Preferences { compact: false })
}
```

Run `cargo run --offline` in your project. At 336 points wide, the 16-point margins leave 304 points for one row. Below that width, both controls get the full column width. Turn the switch on to shrink the gap and enable **Reset**.

## Choose a title bar

`Window::system_style` places the title bar above the content. Read `ui.system_style()` inside `view` so a change in appearance updates your colors.

[Settings](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/main.rs) uses `unified_titlebar()` to extend content behind the window buttons. Reserve the top-left 84 × 44 points. Unhandled presses in the top 52 points can drag the window.

## Scroll under a fixed header

Pass the area below the header to [`Ui::with_clip`](/docs/api/lil-ui/Ui#method.with_clip). Keep the clip fixed and subtract the scroll offset from the row’s position. Give each control its full rectangle and keep its ID stable as the row moves.

```rust
use lil_ui::{Rect, Ui};

pub fn compact_row(ui: &mut Ui<bool>, viewport: Rect, offset: f32, compact: bool) {
    let row = Rect::new(viewport.x, viewport.y - offset, viewport.w, 32.);
    ui.with_clip(viewport, |ui| {
        ui.system_switch(1, row, "Compact spacing", compact, !compact);
    });
}
```

At an offset of 12 points, the row is still 32 points tall. The bottom 20 points are visible. Metal draws the label and AppKit places the switch in the same frame.

If half a [glass toolbar](/docs/components/glass) scrolls under the header, AppKit keeps the toolbar and its buttons at their original size. A parent view hides the part under the header. Only the visible part accepts clicks. The runtime omits fully hidden rows from the list of [visible elements](/docs/api/lil-ui/Runtime#method.elements).

## Check resizing

From `Rust/`, run the Settings regression test that shrinks and expands the form while search has focus.

```sh
cargo test --offline --locked -p lil-settings searching_across_sections
```

This [headless test](/docs/guides/headless) supplies a system style to the runtime. Use the live window to check AppKit focus rings and keyboard navigation.
