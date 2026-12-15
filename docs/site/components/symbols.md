# SF Symbols

SF Symbols are named icons from the installed macOS catalog that you can size, tint and draw on the canvas.

## Usage

Pass [`Ui::symbol`](/docs/api/lil-ui/Ui#method.symbol) a named symbol, a rectangle in window points and a color. The renderer centers the glyph inside the largest square that fits. A slot 28 points wide and 20 points tall leaves four points on each side.

```rust
use lil_ui::{Color, Icon, Rect, Symbol, SymbolWeight, Ui};

pub fn folder_icon<A>(ui: &mut Ui<A>) {
    let folder = Symbol::new("folder.fill")
        .weight(SymbolWeight::Semibold)
        .fallback(Icon::Folder);
    let slot = Rect::new(12., 8., 28., 20.);
    ui.symbol(folder, slot, Color::rgb(0x3478f6));
}
```

## Try it in UI Playground

From `Rust/` on macOS, open [Symbols](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/appearance.rs). Choose a weight to change the folder outline. In **Outline, fill and tint**, switch between **Outline** and **Filled** to compare the two states of each icon.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action symbols
```

## Weight, fill and tint

The nine [symbol weights](/docs/api/lil-ui/SymbolWeight) range from `UltraLight` to `Black`. The default is `Regular`. A filled symbol has its own name in the catalog. Here a favorite gets a filled heart, a heavier stroke and a red tint while its rectangle stays fixed.

```rust
use lil_ui::{Color, Rect, Symbol, SymbolWeight, Ui};

pub fn heart<A>(ui: &mut Ui<A>, rect: Rect, favorite: bool) {
    let (name, weight, tint) = if favorite {
        ("heart.fill", SymbolWeight::Semibold, Color::rgb(0xef4561))
    } else {
        ("heart", SymbolWeight::Regular, Color::rgb(0x8993a4))
    };
    ui.symbol(Symbol::new(name).weight(weight), rect, tint);
}
```

## Symbol sizes

In **Symbol sizes**, compare the stars at different point sizes. Give each symbol a square of the desired size. The renderer handles the display scale. This example draws a 20-point star at the center of a toolbar slot.

```rust
use lil_ui::{Color, Icon, Rect, Symbol, Ui};

pub fn star<A>(ui: &mut Ui<A>, slot: Rect, tint: Color) {
    let side = 20_f32.min(slot.w).min(slot.h);
    let x = slot.x + (slot.w - side) / 2.;
    let y = slot.y + (slot.h - side) / 2.;
    let bounds = Rect::new(x, y, side, side);
    let star = Symbol::new("star").fallback(Icon::Star);
    ui.symbol(star, bounds, tint);
}
```

## AppKit images

Use [`Decoration::Symbol`](/docs/api/lil-ui/Decoration#variant.Symbol) for a noninteractive image in a [system-styled macOS window](/docs/guides/macos). Set the second argument to `true` for the accent tint or `false` for the secondary tint. Give each decoration a unique, nonzero ID.

```rust
use lil_ui::{Decoration, Rect, Ui};

pub fn document<A>(ui: &mut Ui<A>, rect: Rect, accent: bool) -> bool {
    ui.decorate(441, rect, Decoration::Symbol("doc", accent))
}
```

A `true` result means the host accepted the decoration request. A partially visible image keeps its original size and position inside the clip. `decorate` returns `false` when the image is entirely outside the clip or the window lacks a system style. For a portable window, draw an [icon](/docs/api/lil-ui/Icon) in its place.

## Missing names and fallback icons

Choose **Search** as the fallback, enter `star.fill`, then clear the name. Both previews initially show a star. Once the name is empty, **With fallback** shows a magnifying glass and **No fallback** stays blank.

On the canvas, [`Symbol::fallback`](/docs/api/lil-ui/Symbol#method.fallback) supplies a portable outline in the same bounds and tint when the renderer cannot resolve a name. [Files](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-files/src/view.rs) pairs `magnifyingglass` with `Icon::Search` this way.

## Symbol button

A canvas symbol has no focus target. For a clickable glyph, pass a symbol face to a [system button](/docs/components/button). Its label becomes the tooltip and accessible name. On the portable canvas the button displays the label.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

#[derive(Clone, Copy)]
pub struct OpenFolder;

pub fn open_folder(ui: &mut Ui<OpenFolder>, rect: Rect) {
    let button = Control::button("Open folder", OpenFolder);
    ui.system_button(42, rect, button, ButtonFace::Symbol("folder"));
}
```

## API reference

| API | Use |
| --- | --- |
| [`Ui::symbol`](/docs/api/lil-ui/Ui#method.symbol) | Draw a tinted glyph in canvas paint order. |
| [`Symbol::fallback`](/docs/api/lil-ui/Symbol#method.fallback) | Supply a vector icon when a name cannot be resolved. |
| [`Ui::icon`](/docs/api/lil-ui/Ui#method.icon) | Draw a portable outline directly. |
| [`Ui::decorate`](/docs/api/lil-ui/Ui#method.decorate) | Request an image from AppKit. |
| [`Ui::with_clip`](/docs/api/lil-ui/Ui#method.with_clip) | Limit drawing to a parent region without shifting the glyph. |
| [`Scene::symbol`](/docs/api/lil-scene/Scene#method.symbol) | Draw a glyph inside a [custom control](/docs/components/custom). |
