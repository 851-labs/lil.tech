# SF Symbols

SF Symbols are named icons from the installed macOS catalog that you can size, tint and draw on the canvas.

## Usage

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

## Size and alignment

The shorter side of the rectangle sets the size of the square that holds the symbol. The slot above is 28 points wide and 20 points tall, leaving four points on either side of a centered 20-point square. Clipping trims the visible part of the symbol without moving its center.

`Symbol::new` accepts a string literal or an owned `String`. The default weight is `SymbolWeight::Regular`. Use `.weight(...)` to match nearby text. The renderer uses the supplied color as a monochrome tint.

## Missing symbols

If the renderer cannot resolve a name, it draws the fallback icon in the same square with the same tint and clip. Without a fallback, that space stays empty.

[Files](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-files/src/view.rs) pairs `magnifyingglass` with `Icon::Search` for an empty results list. For a portable icon on every host, call `ui.icon(Icon::Search, slot, color)` directly.

## Accessible actions

A symbol is decorative and has no focus target. For a clickable glyph, pass `ButtonFace::Symbol("folder")` to a [system button](/docs/components/button) labeled **Open folder**. Inside a [custom control](/docs/components/custom), use [`Scene::symbol`](/docs/api/lil-scene) to draw the glyph in the control’s bounds.
