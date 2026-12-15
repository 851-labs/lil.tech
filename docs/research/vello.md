[Engine notes](../README.md) / [Research](README.md)

# Vello

Vello is a family of 2D renderers written in Rust. A UI framework gives Vello shapes, colors, text and images. Vello turns those instructions into pixels. The framework still decides how big a tab should be and what happens when you click it. [[1]](#ref-1)

**On this page**

- [How Vello draws a rounded rectangle](#how-vello-draws-a-rounded-rectangle)
- [Moving the tab by one pixel](#moving-the-tab-by-one-pixel)
- [A thin gap between two panes](#a-thin-gap-between-two-panes)
- [Fading a group of shapes](#fading-a-group-of-shapes)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How Vello draws a rounded rectangle

Vello GPU, previously called Vello Hybrid, divides the work between the CPU and the GPU. Here’s what it does with the outline of a rounded tab. [[1]](#ref-1) [[2]](#ref-2)

1. The CPU approximates the curved corners with short straight lines. It divides the image into 4 × 4 pixel tiles and finds which ones the outline crosses.
2. At the edges, a shape may cover only part of a pixel. Vello records how much of each pixel it covers. A long solid section in the middle can be described by its start and end positions. [[3]](#ref-3)
3. The GPU draws horizontal strips. Its shader uses the coverage values to calculate how much of the tab’s color to apply at each edge. [[3]](#ref-3)

A plain rectangle aligned with the axes can take a shorter path. Vello can fill its center and process up to four narrow edges separately. A curved clip can prevent that shortcut. [[4]](#ref-4)

## Moving the tab by one pixel

I moved a rounded rectangle 1,024 pixels wide and 64 pixels tall down the screen one pixel at a time. Its corner radius was 6 pixels. Vello produced 33 strip records at every position, but the amount of edge data changed. [[5]](#ref-5)

| Top of the tab | Bytes of coverage data |
| --- | --- |
| 4 px | 608 |
| 5 px | 8,704 |
| 6 px | 8,704 |
| 7 px | 8,704 |
| 8 px | 608 |

At y = 4 and y = 8, the long edges lined up with the tile boundaries. Vello could skip those horizontal segments. The table measures one CPU buffer. To find out whether this affects frame time we’d have to time the renderer separately. [[5]](#ref-5)

## A thin gap between two panes

I drew two opaque white rectangles side by side on a transparent image. The left rectangle ended exactly where the right one started. Then I moved their shared edge across a single pixel and checked that pixel’s opacity. [[5]](#ref-5) [[6]](#ref-6)

| Position of the shared edge | 8 | 8.25 | 8.5 | 8.75 | 9 |
| --- | --- | --- | --- | --- | --- |
| Opacity out of 255 | 255 | 207 | 191 | 207 | 255 |

At 8.5 each rectangle covers a different half of the pixel. Antialiasing turns each half into a 50% opacity value. The renderer no longer knows which half each rectangle covered. Blending 50% over 50% gives 75% opacity, so some of the background shows through. [[6]](#ref-6) [[7]](#ref-7)

I repeated the test with a solid background in the first pane’s color across both panes, then drew the second pane on top. The pixel stayed fully opaque at all five positions. That works for adjacent opaque panes that are meant to touch.

## Fading a group of shapes

Imagine the × on a close button. If we draw its two strokes separately at 50% opacity, the center where they cross is darker. If we draw the whole icon first and then fade it, every part has the same opacity. [[7]](#ref-7)

| Test with two overlapping rectangles | Opacity where they overlap |
| --- | --- |
| Fade each rectangle separately | 192 out of 255 |
| Fade the group once | 128 out of 255 |

A group can need a temporary image. Vello reuses that memory where possible. It can also skip earlier drawing commands when an opaque shape completely covers them. A translucent pane doesn’t give us that guarantee. [[8]](#ref-8) [[9]](#ref-9)

<details>
<summary>Rust code for the coverage, edge and opacity tests</summary>

Use the linked Vello revision in a directory called `src`. Next to it, create `renderprobe/Cargo.toml` and `renderprobe/src/main.rs` with the contents below. Run `cargo run --release` from `renderprobe`. Debug and release results agreed. The tests use Vello CPU and the shared strip generator on Apple silicon. They do not time the GPU.

```toml
[package]
name = "renderprobe"
version = "0.0.1"
edition = "2024"

[dependencies]
vello_cpu = { path = "../src/vello_cpu", default-features = false, features = ["std", "u8_pipeline", "f32_pipeline"] }
vello_common = { path = "../src/vello_common", default-features = false, features = ["std"] }
```

```rust
use vello_cpu::{
    FillDraw, Layer, Pixmap, RasterizerSettings, RenderContext, RenderMode, Resources,
    color::palette::css::WHITE,
    kurbo::{Affine, Rect, Shape},
};
fn run(q: bool, paths: bool, split: f64, scenario: &str) -> [u8; 3] {
    let mut ctx = RenderContext::new(16, 8);
    let mut resources = Resources::new();
    let mut pix = Pixmap::new(16, 8);
    let group = scenario == "group";
    let opacity = if scenario == "per_part" { 0.5 } else { 1.0 };
    if group {
        ctx.push_layer(Layer::default().with_opacity(0.5), Affine::IDENTITY);
    }
    let mut draw = |left, right| {
        let r = Rect::new(left, 0., right, 8.);
        if paths {
            ctx.fill(FillDraw::new(&r.to_path(0.1), WHITE.with_alpha(opacity)))
        } else {
            ctx.fill(FillDraw::new(r, WHITE.with_alpha(opacity)))
        }
    };
    match scenario {
        "one" => draw(0., 16.),
        "neighbors" => {
            draw(0., split);
            draw(split, 16.);
        }
        "underpaint" => {
            draw(0., 16.);
            draw(split, 16.);
        }
        "per_part" | "group" => {
            draw(0., 10.);
            draw(7., 16.);
        }
        _ => unreachable!(),
    }
    if group {
        ctx.pop_layer()
    }
    ctx.flush();
    let mode = if q {
        RenderMode::OptimizeQuality
    } else {
        RenderMode::OptimizeSpeed
    };
    ctx.render_with(
        &mut pix,
        &mut resources,
        RasterizerSettings {
            render_mode: mode,
            ..Default::default()
        },
    );
    [5usize, 8, 12].map(|x| pix.data_as_u8_slice()[4 * (16 * 3 + x) + 3])
}
fn main() {
    strips();
    for q in [false, true] {
        for p in [false, true] {
            println!("quality={q} paths={p} alpha at x=5,8,12");
            for split in [8., 8.25, 8.50, 8.75, 9.] {
                println!(
                    "  neighbors split {split} {:?}",
                    run(q, p, split, "neighbors")
                );
            }
            for s in ["one", "underpaint", "per_part", "group"] {
                println!("  {s} {:?}", run(q, p, 8.5, s));
            }
        }
    }
}
fn strips() {
    use vello_common::{
        fearless_simd::Level,
        kurbo::RoundedRect,
        peniko::Fill,
        strip_generator::{GenerationMode, StripGenerator, StripStorage},
    };
    for (dx, dy) in [
        (0., 0.),
        (0.5, 0.),
        (0., 0.5),
        (0., 1.),
        (0., 2.),
        (0., 3.),
        (0., 4.),
    ] {
        for (w, h, nx, ny) in [
            (128, 64, 1, 1),
            (1024, 64, 1, 1),
            (1024, 256, 1, 1),
            (1024, 256, 16, 16),
        ] {
            let mut g = StripGenerator::new(w + 12, h + 12, Level::baseline());
            let mut s = StripStorage::new(GenerationMode::Append);
            let dw = (w / nx) as f64;
            let dh = (h / ny) as f64;
            for y in 0..ny {
                for x in 0..nx {
                    let (x0, y0) = (x as f64 * dw + dx + 4., y as f64 * dh + dy + 4.);
                    let r = RoundedRect::new(x0, y0, x0 + dw, y0 + dh, 6.);
                    g.generate_filled_path(
                        r.to_path(0.1),
                        Fill::NonZero,
                        Affine::IDENTITY,
                        None,
                        &mut s,
                        None,
                    );
                }
            }
            println!(
                "d=({dx},{dy}) size={w}x{h} grid={nx}x{ny} strips={} record_bytes={} alpha_bytes={}",
                s.strips.len(),
                size_of_val(&s.strips[..]),
                s.alphas.len()
            );
        }
    }
}
```

</details>

## Pros and cons

| Approach | Useful for | Cost |
| --- | --- | --- |
| GPUI-style Metal rectangles | Tabs, panes and focus rings. | Each new type of shape needs its own drawing code. |
| Vello CPU | Complex paths and pixel tests without a GPU. | The CPU draws and blends the pixels. |
| Vello GPU | Arbitrary paths with ordinary graphics shaders. | The CPU prepares geometry and sends coverage data to the GPU. |
| Original Vello compute renderer | Preparing and drawing complex scenes on the GPU. | Needs compute support and temporary buffers. |

The original compute renderer reserves room for 32 MiB of per-tile commands in the revision I checked. That figure is a configured capacity. Our first renderer could draw panes with simple Metal rectangles, as GPUI does, and use the shared-edge test to check the resulting pixels as a divider moves. [[1]](#ref-1) [[10]](#ref-10) [[11]](#ref-11)

## References

<a name="ref-1"></a>**[1] Linebender.** [Vello source](https://github.com/linebender/vello/tree/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff) · [Architecture](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/ARCHITECTURE.md#L3-L65) · [Choosing a renderer](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/README.md#L14-L44) · [Vello GPU API](https://docs.rs/vello_gpu/0.5.0/vello_gpu/) · [Vello CPU API](https://docs.rs/vello_cpu/0.5.0/vello_cpu/) · [Vello Hybrid name change](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/CHANGELOG.md#L101-L116). Source revision ffdf0ee, December 2026.

<a name="ref-2"></a>**[2] Linebender.** [Scene processing](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/scene.rs#L332-L352) · [Filled paths](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/scene.rs#L402-L421) · [Generating strips](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/strip_generator.rs#L121-L201) · [Tile size](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/tile.rs#L261-L266)

<a name="ref-3"></a>**[3] Raph Levien and Linebender.** [Sparse strip path rendering, issue 670](https://github.com/linebender/vello/issues/670) · [Strip records](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/strip.rs#L15-L64) · [Vertex shader](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu_shaders/shaders/render.wesl#L228-L264) · [Coverage lookup](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu_shaders/shaders/render.wesl#L384-L405) · [Pixel color](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu_shaders/shaders/render.wesl#L479-L490)

<a name="ref-4"></a>**[4] Linebender.** [Rectangle drawing](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/scene.rs#L500-L545) · [Clipping conditions](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/scene.rs#L571-L594) · [Edges and interiors](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/rect.rs#L9-L91)

<a name="ref-5"></a>**[5] Linebender.** [Storage for coverage values](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/strip_generator.rs#L19-L26) · [CPU rendering modes](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_cpu/src/render.rs#L121-L132) · [Horizontal edges](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/tile.rs#L583-L595) · [Alternative tiling path](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_common/src/tile.rs#L1000-L1010). Code exercised in the Rust test below.

<a name="ref-6"></a>**[6] Raph Levien.** [Conflation artifacts, issue 49](https://github.com/linebender/vello/issues/49). November 2020.

<a name="ref-7"></a>**[7] W3C and Linebender.** [Simple alpha compositing](https://www.w3.org/TR/compositing-1/#simplealphacompositing) · [Compositing groups](https://www.w3.org/TR/compositing-1/#groups) · [Opacity tests](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_tests/tests/opacity.rs#L10-L32)

<a name="ref-8"></a>**[8] Linebender.** [Layer scheduling](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_gpu/src/schedule/mod.rs#L6-L86) · [Reusing texture pages](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_tests/tests/gpu_schedule.rs#L95-L114)

<a name="ref-9"></a>**[9] Linebender contributors.** [Opaque images, PR 1327](https://github.com/linebender/vello/pull/1327) · [Linebender in December 2025](https://linebender.org/blog/tmil-24/) · [Drawing order tests](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/vello_tests/tests/gpu_depth.rs#L13-L58)

<a name="ref-10"></a>**[10] Raph Levien and Linebender.** [Memory management, issue 366](https://github.com/linebender/vello/issues/366) · [Command types](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/research/vello_encoding/src/config.rs#L352-L360) · [Buffer sizes](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/research/vello_encoding/src/config.rs#L398-L408) · [Allocations](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/research/vello_research/src/render.rs#L232-L245) · [Compute shader loop](https://github.com/linebender/vello/blob/ffdf0eec8ab4bf1b6a20181b9935ece1567426ff/research/vello_shaders/shader/fine.wgsl#L1076-L1114)

<a name="ref-11"></a>**[11] Zed Industries.** [GPUI’s Metal shader for rectangles](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_apple/src/shaders.metal#L109-L201). Revision 610ea4b.
