# Glass

Glass adds a floating background behind a group of native controls.

## Usage

In a [system-styled macOS window](/docs/guides/macos), pass [`Decoration::Glass`](/docs/api/lil-ui/Decoration#variant.Glass) to [`Ui::decorate`](/docs/api/lil-ui/Ui#method.decorate) and place a [segmented control](/docs/components/segmented-control) inside it. Give the decoration its own unique, nonzero ID.

```rust
use lil_ui::{Decoration, Rect, Ui};

pub fn view_mode(ui: &mut Ui<u32>, bar: Rect, selected: u32) {
    ui.decorate(183, bar, Decoration::Glass);
    let modes = [
        (180, "Icons", 180),
        (181, "List", 181),
        (182, "Columns", 182),
    ];
    ui.segmented(bar.inset(9.), modes, Some(selected));
}
```

Each segment sends its ID to `App::update`. Store the ID and pass it back as `selected`. Changing the view mode leaves the toolbar background in place.

## Try it in UI Playground

From `Rust/` on macOS, open [Glass](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/controls.rs). Select **List** and toggle **Use solid background** to compare the two backgrounds. With **Reduce Transparency** on, the playground keeps the solid background and disables the switch.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action glass
```

With **Use solid background** off and **Reduce Transparency** disabled, scroll the toolbar halfway under the page header. The visible part should still show the colors behind the glass. The segments keep their size as they pass under the header.

## Symbol buttons

One glass surface can sit behind several [symbol buttons](/docs/components/button). This toolbar gives each button a slot and sends the index of the [symbol](/docs/components/symbols) to toggle. Use `saved[index] = !saved[index]` in your update handler.

```rust
use lil_ui::layout::{Track::Weight, row};
use lil_ui::{ButtonFace, Control, Decoration, Rect, Ui};

pub fn toolbar(ui: &mut Ui<usize>, bar: Rect, saved: [bool; 3]) {
    ui.decorate(184, bar, Decoration::Glass);
    let slots = row(bar.inset(8.), 8., [Weight(1.); 3]);
    let buttons = [
        [("Favorite", "star"), ("Unfavorite", "star.fill")],
        [("Like", "heart"), ("Unlike", "heart.fill")],
        [
            ("Bookmark", "bookmark"),
            ("Remove bookmark", "bookmark.fill"),
        ],
    ];
    for (i, slot) in slots.into_iter().enumerate() {
        let (label, icon) = buttons[i][usize::from(saved[i])];
        let button = Control::button(label, i);
        ui.system_button(185 + i as u32, slot, button, ButtonFace::Symbol(icon));
    }
}
```

## Layering and availability

The native surface sits above the canvas and below the system controls. Keep canvas captions outside the bar. The decoration takes no pointer input or keyboard focus.

The [macOS host](https://github.com/851-labs/lil.tech/blob/main/Rust/engine/lil-macos/native/controls.m) uses [`NSGlassEffectView`](https://developer.apple.com/documentation/appkit/nsglasseffectview) when the SDK and system support macOS 26. Otherwise it uses [`NSVisualEffectView`](https://developer.apple.com/documentation/appkit/nsvisualeffectview) for a blurred background.

`Ui::decorate` returns `false` for glass when the window has no system style, **Reduce Transparency** is on, or the bar has no [visible area](/docs/api/lil-ui/Ui#method.with_clip). For a solid background, draw a fill before the controls and set the [color’s alpha](/docs/components/colors) to `1.`.
