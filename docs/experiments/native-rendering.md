[Engine notes](../README.md) / [Roadmap](../roadmap.md)

# Checking the native renderer

Run these commands from `Rust/` on a Mac with Xcode. The renderer draws directly into a Metal texture. It works with the display locked.

```sh
cargo test --locked -p lil-macos
cargo test --locked -p lil-app
cargo run --release --locked -p lil-app -- --render tabs --scale 2 |
  ffmpeg -f image2pipe -c:v pam -framerate 60 -i - -pix_fmt yuv420p tabs.mp4
```

FFmpeg is only needed to convert the stream of RGBA frames into a video. Use `--scale 1` for 820 × 560 pixels or `--scale 2` for 1640 × 1120.

## When the window stops drawing

The window needs macOS 14 or later. Run `cargo run -p lil-app` to open it. Add `-- --demo` to start the script four seconds later.

The following checks use AppKit and a real display link. The window stays invisible, ignores the mouse and never takes focus. They need a logged-in desktop.

```sh
cargo run -p lil-macos --example wake
cargo run -p lil-app -- --smoke 1000
cargo run -p lil-app -- --demo --smoke 16500
```

The [wake example](../../Rust/engine/lil-macos/examples/wake.rs) requests three frames, waits a quarter second, then sends a message from a worker. There should be one more frame. Across four runs here, the next draw callback started 4.5 to 7.8 ms after the message reached the main thread. This measurement ends before the GPU presents the frame.

The [idle check](../../Rust/engine/lil-macos/tests/window.m) sends the hidden window four notifications while the display link is paused. Changing visibility, announcing the same size or scale, and repeating an unchanged Reduce Motion setting should all leave it asleep. A real resize and a message from a worker still wake it.

An idle window drew once. The demo drew 1,504 frames on this Mac and finished on tab 1 with pane 4 focused. The number of frames depends on the display. In smoke mode the timer starts immediately and the window closes after the requested number of milliseconds.

## Do AppKit and Metal move together?

Run this optional check from `Rust/` on a logged-in Mac with an awake display, macOS 14.4 or later and a matching or newer SDK. It runs separately from the automated checks. If Screen Recording access is unavailable, it prints `SKIP` and exits with code 77 without requesting permission.

```sh
engine/lil-macos/tests/presentation.sh
```

The [test](../../Rust/engine/lil-macos/tests/presentation.m) moves a blue Metal rectangle and a red AppKit view up and down at the same height for about three seconds. Its window sits behind the desktop and ignores input. It checks the process and window IDs before using [ScreenCaptureKit’s single-window filter](https://developer.apple.com/documentation/screencapturekit/sccontentfilter/init%28desktopindependentwindow%3A%29). It samples only that window, excludes the pointer and audio, and saves no images.

The check compares the two vertical centers in each frame. It needs both markers in at least 30 frames and 90% of samples, with at least 20 position changes spanning 100 points. It fails if the centers differ by more than one point in over 1% of paired frames. A stationary image cannot pass.

## Clicking a word after a resize

Try “Please review it.” at 16 points. On this Mac, at 99 points wide, “review” starts the second line. At 100 points wide it fits on the first line. The paragraph is two lines tall in both cases, so caching the layout by height would send a click to the wrong word.

The [paragraph test](../../Rust/engine/lil-macos/tests/paragraph.rs) finds the wrap width using the current system font. The [pixel test](../../Rust/engine/lil-macos/tests/paragraph_pixels.rs) draws both sizes at 1× and 2× and checks that clicks on the letters in “review” land in the corresponding range of UTF-8 bytes. On this Mac all 1,834 sampled pixels passed. Highlighting currently uses one rectangle per line. A selection in mixed left-to-right and right-to-left text may need several.

## How much time does text layout take?

When you press the shortcut to shrink the inbox by 48 points, its width changes over 62 frames in our 120 Hz simulation. The line breaks in Dani’s message change on just four of those frames. Moving focus to another pane leaves the width unchanged, so the inbox can reuse the paragraph.

Run the [timing test](../../Rust/multiplexer/lil-app/src/mail/timing.rs) from `Rust/`. The desktop supplies the changing widths. The timer covers the inbox alone.

```sh
cargo test --release --locked --offline -p lil-app mail_resize_cost -- --ignored --nocapture
```

The test uses a 1040 × 680 window and a 318-byte message. After one warm-up cycle it resizes, changes focus and zooms ten times. It draws the inbox twice at the same instant and checks that both versions match. It then times paragraph creation separately at the same widths.

| CPU work on an M4 Max, macOS 27.2.1 | Samples | Median | 95th percentile |
| --- | ---: | ---: | ---: |
| Prepare the inbox after a width change | 3,040 | 169 µs | 202 µs |
| Prepare it again at the same width | 3,040 | 0.63 µs | 1.04 µs |
| Change focus at a fixed width | 1,700 | 0.54 µs | 0.67 µs |
| Create just the paragraph in a separate pass | 3,040 | 168 µs | 199 µs |

The line breaks changed 510 times in 3,040 width changes. Reusing the previous layout whenever the line count stays the same would miss the one-point change in the [word selection example](#clicking-a-word-after-a-resize).

These timings cover CPU work to prepare the inbox. Drawing the rest of the window, updating the native field, drawing pixels with Metal and presenting them on screen happen outside the timer. This short message already fits comfortably into the 8.33 ms between refreshes at 120 Hz. A longer thread with several visible paragraphs is a better test before adding another cache.

## Input and accessibility

Open the command palette with ⌘K. While it’s open, AppKit exposes the search field and a button for each visible result. Filtering can move “split pane down” to the first row. Its button keeps its identity and a client holding the old first button can no longer press it. The same check applies to a mouse press that began before the results changed.

Run [`engine/lil-macos/tests/check.sh`](../../Rust/engine/lil-macos/tests/check.sh) from `Rust/`. It sends events directly to its own hidden views. It checks keyboard modifiers, a drag outside the window, resizing, loss of focus and a late wake after close. It also checks that reordered tabs keep their accessibility elements and closed panes stop accepting presses.

In the [sample inbox](mail-filter.md#try-it-in-a-pane), AppKit exposes the visible senders, selected message, subject, body and available filter buttons. The reply field stays a native text field. Tab 1, pane 1, message 1 and palette result 1 can all exist in the same session. The [window test](../../Rust/engine/lil-macos/tests/window.m) presses each one and checks which action runs. Opening the palette disables the old message controls, even if a client still has references to them.

The [text field test](../../Rust/engine/lil-macos/tests/field.m) selects an emoji and starts composing Japanese text. While the character is still marked, it moves the field and checks the candidate window’s anchor. The native editor keeps its selection, undo stack and uncommitted text. Clipboard shortcuts go to a test editor so the test leaves your clipboard alone. A live input method and VoiceOver still need a manual pass.

## What should match?

Split the window to the right. At rest the left pane has a one-point border, the right pane has a two-point focus ring and the gap between them is eight points wide. The [pixel test](../../Rust/multiplexer/lil-app/src/view.rs) reads back both scales. It also checks that the pane label has visible ink.

The [scene tests](../../Rust/multiplexer/lil-app/src/scene.rs) cover which pane receives a click, how a dragged tab covers another tab and where the focus ring goes while a tab closes. The [Metal tests](../../Rust/engine/lil-macos/src/metal.rs) check the colour at the edge of a clip, overlapping shapes and text that moves without changing its appearance.

## Comparison with the prototype

We ran the original [GPUI build](https://github.com/851-labs/lil.tech/tree/15646eb63203098aa95e2418b604bd3078b95fc4/Rust) and the native renderer with the same scripts. Each step advances time by 1/60 second. The frame counts include 45 frames at rest.

| Replay | GPUI | Native 1× | Native 2× |
| --- | ---: | ---: | ---: |
| `demo` | 827 | 827 | 827 |
| `tabs` | 615 | 615 | 615 |
| `hold` | 921 | 921 | 921 |

The active tab, the tab order and the tab under the pointer agreed after all 42 drag steps and 33 keyboard steps. We compared 11 frames per scale, including mid-animation frames. The old hidden window was one point taller than requested. We scaled both outputs to the same size to compare shapes and text. That caught a two-and-a-half-point error in the placement of the lines below each pane title.

With that spacing corrected, the largest share of pixels differing by more than 3 out of 255 in any RGB channel was 2.07% at 1× and 1.00% at 2×. Font rasterization and edge smoothing still differ. These checks tell us what the engine drew. A real display is needed to measure when someone saw it.
