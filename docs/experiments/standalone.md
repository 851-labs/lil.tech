[Engine notes](../README.md) / [Build your first app](../getting-started.md) / [Roadmap](../roadmap.md)

# Checking the standalone apps

The [test runner](../../Rust/check-engine.py) builds the apps and compares their answers. You can also run the native tests without opening a visible window. Run these commands from `Rust/`.

- [Run the checks](#run-the-checks)
- [Where the apps run](#where-the-apps-run)
- [What the apps test](#what-the-apps-test)
- [Resizing a paragraph](#resizing-a-paragraph)
- [Inspect a frame](#inspect-a-frame)
- [What still needs a person](#what-still-needs-a-person)

## Run the checks

```sh
cargo test --offline --locked --workspace --all-features
python3 -E check-engine.py
```

The first command includes the desktop regression tests. The second checks the engine and the five apps independently.

| Check | What it catches |
| --- | --- |
| [Build in a fresh directory](../../Rust/tests/standalone.py) | Inspects every declared dependency, including optional and OS-specific ones. Copies just the eight engine crates, builds `lil-ui` without its native feature, then builds and tests an independent counter with an empty Cargo cache. |
| [Compare CLI and MCP](../../Rust/tests/actions.py) | Discovers actions in each binary, checks the arguments and compares replies. A new action fails this check until it has a successful test through both interfaces. |
| [Native apps](../../Rust/tests/native_apps.py) | Checks image dimensions and nonempty pixels at 1× and 2×. Runs each app in three hidden windows, once on its own and once for each live protocol. |
| [Rapid typing](../../Rust/tests/rapid.m) | Sends keys to the test app before the next display frame. Checks which search field or note received them. |
| [AppKit bridge](../../Rust/engine/lil-macos/tests/check.sh) | Tests accessibility, editing, file watching and window events with AddressSanitizer and UndefinedBehaviorSanitizer. |

For the last three checks, use `python3 -E check-engine.py --native` from a logged-in Mac with Xcode. They run against the local display server. They never need to take over the keyboard or pointer.

To exercise the portable code on a second target, install `wasm32-wasip1` for the [pinned toolchain](../../Rust/rust-toolchain.toml) and use [the repo’s Node version](../../.node-version).

```sh
rustup target add wasm32-wasip1
python3 -E check-engine.py --wasi
```

You can combine the two flags. [Node runs](../../Rust/tests/wasi.mjs) Rust tests and the five headless apps with a temporary directory. This covers the portable code and both command protocols. Native windows, the threaded live connection and tests that need unwinding require a different target.

## Where the apps run

We checked the five apps from the same sources. Only the first two rows below include execution. Linking catches missing platform symbols, but it can’t tell us whether the app behaves correctly on another OS.

| Target | What we checked |
| --- | --- |
| Apple Silicon Mac | Ran the workspace in debug and release. Checked Metal at both scales, accessibility, editing and hidden windows. |
| WebAssembly with WASI | Ran portable tests under Node and compared all 70 actions over the CLI and MCP. The runner skips three tests that expect a panic. |
| Intel Mac | Built the apps with the native backend and linked against the Mac SDK. |
| Linux on x86-64 and Arm64 | Linked all five headless apps as static musl executables with Rust’s linker. |
| Windows on x86-64 | Linked all five headless apps for the GNU target using Zig’s C toolchain. Also checked the MSVC target with Clippy. |

Only macOS has a native window backend. The [platform adapter guide](../architecture.md#platform-adapters) lists what another host would need to provide. To check the API in isolation, run `cargo test --locked --offline -p lil-ui --no-default-features --test backend`.

## What the apps test

The five apps expose **70 actions** in total. `status` is a built-in query. The [comparison](../../Rust/tests/actions.py) also sends rejected requests and checks that later commands still work.

| App | Actions | Example assertion |
| --- | ---: | --- |
| [Calculator](../../Rust/apps/lil-calculator/src/tests.rs) | 20 | Pointer, keyboard, accessibility activation and a script all produce 15 for `12 + 3 =`. |
| [Settings](../../Rust/apps/lil-settings/src/tests.rs) | 11 | Filtering and sorting preserve focus by ID. Hover changes the drawing without rebuilding the layout. The window goes idle afterward. |
| [Files](../../Rust/apps/lil-files/src/browser.rs) | 18 | With 100,000 entries and a 450-point list, the app builds 14 rows at the start, 16 partway through and 14 at the end. The counts include a spare row on each available side. |
| [Notes](../../Rust/apps/lil-notes/src/tests.rs) | 6 | A stale write fails. A late edit for an old document never lands in the new one. The inspection output omits note content. |
| [Playground](../../Rust/apps/lil-playground/src/tests.rs) | 15 | Catch the puck at 75 ms and release it at 182 ms. Its position and velocity agree across six simulated frame rates from 30 to 240 Hz, both at release and at 201 ms. |

The Files test counts rows constructed for display. The app still holds all entries in memory and has to search or sort them. The Playground test checks the math. A real display can still miss a frame.

## Resizing a paragraph

On an M4 Max, [this test](../../Rust/engine/lil-macos/tests/paragraph.rs) laid out the same mixed-language paragraph at widths from 160 to 560 points, five times each. Preparing it from scratch averaged **166 µs** per layout. Reusing `PreparedParagraph` and changing the width averaged **5.5 µs**. These are CPU timings from one release build. They exclude drawing, input and display latency.

```sh
cargo test --offline --locked -p lil-macos --release --test paragraph reflow_cost -- --ignored --nocapture
```

Preparation helps when the text and font stay the same. A new width can move a word even when the paragraph height stays the same. The tests compare the line breaks, hit positions and selection rectangles with a fresh layout. AppKit manages the active Notes editor separately.

## Inspect a frame

```sh
cargo run --offline --quiet -p lil-playground -- --action 'seek 230' --inspect
cargo run --offline --quiet -p lil-files -- --size 960 628 --action last --render 2 > /tmp/lil-files.pam
```

`--inspect` prints the control IDs, roles, names, clipped bounds, focus, pointer capture, animation state and counters. `--render 2` writes a frame with two pixels per window point on a Mac. The result here is a 1920 × 1256 PAM image. It includes the app’s visible content, including any text you typed. Use generated data when sharing screenshots.

## What still needs a person

- With VoiceOver running, navigate the controls, scroll a long list and check what gets announced when the selection changes. The automated checks exercise the native accessibility objects in process.
- Try a real input method while editing a note. Resize, commit a composition, then undo. The tests use synthetic input and marked ranges.
- Measure input latency, missed refreshes, energy use and idle wakeups on a physical display. A successful offscreen render doesn’t answer those questions.
- Test native backends on Windows and Linux once they exist.
