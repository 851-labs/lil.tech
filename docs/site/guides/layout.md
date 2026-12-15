# Layout

Divide the window into rectangles with `row`, `column`, and `Grid`, then pass those rectangles to your controls.

## Fit a calculator keypad

Start with `ui.bounds()` in `App::view`. The origin is the top left of the window. All distances are in points, with x increasing to the right and y increasing downward. You can test the same layout with a plain `Rect`.

This example reserves a display above a keypad. The erase button sits beside the result, and the zero key spans two columns on the bottom row.

```rust
use lil_ui::Rect;
use lil_ui::layout::{Grid, Track::*, column, row};

fn main() {
    let window = Rect::new(0., 0., 320., 480.);
    let [display, pad] = column(window.inset(12.), 8., [Fixed(48.), Weight(1.)]);
    let [erase, result] = row(display, 8., [Fixed(40.), Weight(1.)]);
    let keys = Grid::uniform(pad, 4, 5, 8.);
    let zero = keys.span(0, 4, 2, 1).unwrap();
    let decimal = keys.cell(2, 4).unwrap();

    assert_eq!(result.x, erase.right() + 8.);
    assert_eq!(zero.w, 144.);
    assert_eq!(zero.right() + 8., decimal.x);
}
```

Grid coordinates start at zero, column first. Each column is 68 points wide. The zero key also covers the 8-point gap between its two cells. A span outside the grid returns `None`. The [Calculator view](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-calculator/src/view.rs) advances its slot counter by two after placing zero.

## Decide what shrinks first

| Track | How it uses space |
| --- | --- |
| `Fixed(48.)` | Reserves 48 points first. |
| `Content(width)` | Uses a preferred width you measured, after fixed tracks. |
| `Weight(2.)` | Gets twice the remaining space of a sibling with `Weight(1.)`, after gaps. |

When fixed tracks alone exceed the available space, they shrink proportionally. A weighted track can collapse to zero. If the keypad needs a minimum usable height, set `Window::min_size` or switch layouts in a short window.

## Scroll a long list

For equal-height rows, keep a `VirtualList` in your model. A scroll of 30 points moves one whole row and half of the next past the top edge.

```rust
use lil_ui::{Rect, layout::VirtualList};

fn main() {
    let pane = Rect::new(12., 60., 296., 80.);
    let mut list = VirtualList::new(pane, 100_000, 20.);
    list.scroll_by(30.);
    assert_eq!(list.visible(0), 1..6);
    assert_eq!(list.hit_test(16., 60.), Some(1));
    list.reveal(99_999);
    assert_eq!(list.visible(0), 99_996..100_000);
}
```

`visible(0)` includes partial rows. Use `visible(1)` to prepare an extra row on either side. When the selection jumps to the last row, `reveal` scrolls just far enough to show it.

As in [Files](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-files/src/view.rs), draw the rows inside [`ui.with_clip`](/docs/guides/drawing). For a valid index, `list.row(index)` gives you the full row rectangle, so text stays aligned as it crosses the edge. Call `list.resize` when the pane changes size to keep the offset in range.
