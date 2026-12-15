[Engine notes](../README.md) / [Roadmap](../roadmap.md)

# Checking the native renderer

Run these commands from `Rust/` on a Mac with Xcode. The renderer draws directly into a Metal texture. It works with the display locked.

```sh
cargo test --locked -p lil-macos
cargo test --locked -p lil-app --no-default-features --bin lil-native
cargo run --release --locked -p lil-app --no-default-features --bin lil-native -- --render tabs --scale 2 |
  ffmpeg -f image2pipe -c:v pam -framerate 60 -i - -pix_fmt yuv420p tabs.mp4
```

FFmpeg is only needed to convert the stream of RGBA frames into a video. Use `--scale 1` for 820 × 560 pixels or `--scale 2` for 1640 × 1120.

## What should match?

Split the window to the right. At rest the left pane has a one-point border, the right pane has a two-point focus ring and the gap between them is eight points wide. The [pixel test](../../Rust/crates/lil-app/src/native/view.rs) reads back both scales. It also checks that the pane label has visible ink.

The [scene tests](../../Rust/crates/lil-app/src/native/scene.rs) cover which pane receives a click, how a dragged tab covers another tab and where the focus ring goes while a tab closes. The [Metal tests](../../Rust/crates/lil-macos/src/metal.rs) check the colour at the edge of a clip, overlapping shapes and text that moves without changing its appearance.

## Comparison with the prototype

We ran the original [GPUI build](https://github.com/851-labs/lil.tech/tree/15646eb63203098aa95e2418b604bd3078b95fc4/Rust) and the native renderer with the same scripts. Each step advances time by 1/60 second. The frame counts include 45 frames at rest.

| Replay | GPUI | Native 1× | Native 2× |
| --- | ---: | ---: | ---: |
| `demo` | 827 | 827 | 827 |
| `tabs` | 615 | 615 | 615 |
| `hold` | 921 | 921 | 921 |

The active tab, the tab order and the tab under the pointer agreed after all 42 drag steps and 33 keyboard steps. We compared 11 frames per scale, including mid-animation frames. The old hidden window was one point taller than requested. We scaled both outputs to the same size to compare shapes and text. That caught a two-and-a-half-point error in the placement of the lines below each pane title.

With that spacing corrected, the largest share of pixels differing by more than 3 out of 255 in any RGB channel was 2.07% at 1× and 1.00% at 2×. Font rasterization and edge smoothing still differ. These checks tell us what the engine drew. A real display is needed to measure when someone saw it.
