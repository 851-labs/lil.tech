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
| [Native apps](../../Rust/tests/native_apps.py) | Renders each app at its default size at 1× and 2×. At minimum size it checks for visible native controls in a light 1× preview and a dark 2× preview. It also rejects sizes below the minimum. |
| [Live CLI and MCP](../../Rust/tests/native_apps.py) | Runs each app in three hidden windows, once on its own and once for each live protocol. Compares the replies for a sample of commands with the headless model. |
| [Rapid input](../../Rust/tests/rapid.m) | Exercises all five apps before another frame can appear. Checks both Settings layouts, calculator keys, stale file menus, note switches and Playground presets. |
| [AppKit bridge](../../Rust/engine/lil-macos/tests/check.sh) | Tests accessibility, controls, editing, file watching and window events with AddressSanitizer and UndefinedBehaviorSanitizer. |

For the Mac checks, run `python3 -E check-engine.py --native` from a logged-in Mac with Xcode. The windows stay hidden. The [rapid input runner](../../Rust/tests/rapid.py) links its test code into temporary builds and sends events directly to those apps.

To exercise the portable code on a second target, install `wasm32-wasip1` for the [pinned toolchain](../../Rust/rust-toolchain.toml) and use [the repo’s Node version](../../.node-version).

```sh
rustup target add wasm32-wasip1
python3 -E check-engine.py --wasi
```

You can combine the two flags. [Node runs](../../Rust/tests/wasi.mjs) Rust tests and the five headless apps with a temporary directory. This covers the portable code and both command protocols. Native windows, the threaded live connection and tests that need unwinding require a different target.

## Where the apps run

The table summarizes platform checks to date. Only the first two rows include execution. Linking catches missing platform symbols, but it can’t tell us whether the app behaves correctly on another OS.

| Target | What we checked |
| --- | --- |
| Apple Silicon Mac | Ran the workspace in debug and release. Checked Metal at both scales, accessibility, editing and hidden windows. |
| WebAssembly with WASI | Ran portable tests under Node and compared CLI and MCP replies. The runner skips tests that require unwinding after a panic. |
| Intel Mac | Built the apps with the native backend and linked against the Mac SDK. |
| Linux on x86-64 and Arm64 | Linked all five headless apps as static musl executables with Rust’s linker. |
| Windows on x86-64 | Linked all five headless apps for the GNU target using Zig’s C toolchain. Also checked the MSVC target with Clippy. |

Only macOS has a native window backend. The [platform adapter guide](../architecture.md#platform-adapters) lists what another host would need to provide. To check the API in isolation, run `cargo test --locked --offline -p lil-ui --no-default-features --test backend`.

## What the apps test

The five apps expose **81 actions** in total. The count excludes the built-in `status` query. The [comparison](../../Rust/tests/actions.py) also sends rejected requests and checks that later commands still work.

| App | Actions | Example assertion |
| --- | ---: | --- |
| [Calculator](../../Rust/apps/lil-calculator/src/tests.rs) | 20 | Pointer, keyboard, accessibility activation and a script all produce 15 for `12 + 3 =`. |
| [Settings](../../Rust/apps/lil-settings/src/tests.rs) | 22 | General links and sidebar choices share navigation history. A search keeps its text and focus as the window changes from 620 to 400 to 740 points wide. |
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

Use `--inspect` to see the portable layout without opening a window. It prints the control IDs, roles, names, clipped bounds, focus, pointer capture, animation state and counters.

```sh
cargo run --offline --locked --quiet -p lil-playground -- --action 'seek 230' --inspect
```

On a Mac, use `--render` to preview the [native layout](../macos.md#try-settings). The first command below creates a temporary directory. Each launch starts with fresh preferences. The examples show General, Layout at the narrowest width with a sidebar, and the single form at minimum size.

```sh
frames=$(mktemp -d)
cargo run --offline --locked --quiet -p lil-settings -- --render 2 light > "$frames/general.pam"
cargo run --offline --locked --quiet -p lil-settings -- --size 620 500 --action layout --action toggle-compact --render 2 dark > "$frames/layout.pam"
cargo run --offline --locked --quiet -p lil-settings -- --size 400 500 --render 1 light > "$frames/form.pam"
printf '%s\n' "$frames"
```

`--render 2 dark` writes a dark PAM image at two pixels per point. The Layout example is 1240 × 1000 pixels. Omit the appearance to use the current system appearance. The preview includes visible text, including the Notes editor, so use generated data when sharing images.

The [preview renderer](../../Rust/engine/lil-macos/native/preview.m) draws AppKit controls and the editor over the Metal scene. It uses a borderless window and gives symbol buttons a standard push-button bezel so their images remain visible. These previews can reveal clipping and missing controls. They cannot show how a live backdrop refracts through glass or how an active window highlights its controls.

## What still needs a person

- Use a physical keyboard and Full Keyboard Access. Try Tab, Shift-Tab, arrows, Space, Return and Escape. Check that disabled controls are skipped and that focus stays on the same switch after a live command.
- With VoiceOver running, navigate the controls, scroll a long list and check what gets announced when the selection changes. The automated checks exercise accessibility objects in process.
- Try a non-Latin input method in search and in Notes. Resize while composing, commit the text and undo. The tests use synthetic input and marked ranges.
- In a live window, switch between light and dark appearances and try Increase Contrast, Reduce Motion and Reduce Transparency. Check the Playground playback buttons against a real backdrop and verify that their background becomes solid with Reduce Transparency.
- Drag an empty part of the Settings header, then move the window between displays with different scales. Check text, symbols, control positions and hit targets after each move. Measure input latency, missed refreshes, energy use and idle wakeups on physical displays.
- Test native backends on Windows and Linux once they exist.
