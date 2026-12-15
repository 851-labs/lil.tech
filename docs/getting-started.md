[Engine notes](README.md) / [Roadmap](roadmap.md) / [Crate map](architecture.md)

# Build your first lil app

Start with the [counter](../Rust/engine/lil-ui/examples/counter/main.rs). It has one button. Click it, press Space or send `add` from a script. Each calls the same Rust function.

Use the [pinned Rust toolchain](../Rust/rust-toolchain.toml). Opening a native window requires macOS 14 or newer, Xcode with the macOS SDK and a Metal device. Headless apps can run without a window. Cargo builds offline once the toolchain is installed. There are no third-party Rust crates.

- [Run the counter](#run-the-counter)
- [Start a separate project](#start-a-separate-project)
- [Take just the engine](#take-just-the-engine)
- [How the button works](#how-the-button-works)
- [Use a Mac button](#use-a-mac-button)
- [Draw a custom control](#draw-a-custom-control)
- [Try the standalone apps](#try-the-standalone-apps)

## Run the counter

From the repository root, run the following commands. The first app opens a window. Close it before trying the script.

```sh
cd Rust
cargo run --offline --locked -p lil-ui --example counter
printf 'list\nadd\nstatus\n' | cargo run --quiet --offline --locked -p lil-ui --example counter -- --headless
```

Each launch starts at zero. The script prints one JSON reply per line.

```json
{"ok":true,"actions":[{"id":"add","description":"Add one"}]}
{"ok":true,"status":"1"}
{"ok":true,"status":"1"}
```

Use `--live-cli` to type commands into the same process as the open window. For example, click twice, then enter `add` in the terminal. The window and terminal should both show 3. See [Apps and agents](apps.md) for MCP and editing a document.

## Start a separate project

From `Rust/`, this creates a temporary Cargo project and prints its path. It copies the counter and [its test](../Rust/engine/lil-ui/examples/counter/tests.rs). The only direct dependency is a path to `lil-ui` in your checkout.

```sh
(
    engine="$PWD/engine"
    demo=$(mktemp -d)
    cargo new --offline --edition 2024 --vcs none --name counter "$demo/counter"
    cp rust-toolchain.toml "$demo/counter/"
    cp "$engine"/lil-ui/examples/counter/*.rs "$demo/counter/src/"
    printf 'lil-ui = { path = "%s/lil-ui" }\n' "$engine" >> "$demo/counter/Cargo.toml"
    cd "$demo/counter"
    cargo test --offline
    printf 'add\nstatus\n' | cargo run --offline --quiet -- --headless
    pwd
)
```

Move the project to a permanent directory if you want to keep it. Run `cargo run --offline` from there to open the window on a Mac. The library path in `Cargo.toml` must keep pointing to the checkout.

For a headless-only build, add `default-features = false` alongside `path` in that dependency. The same model, controls, layout, scene drawing commands, CLI and MCP work without linking the macOS adapter.

## Take just the engine

From `Rust/` in a Git checkout, run the following command with a new output path.

```sh
python3 -E check-engine.py --export /tmp/lil-engine.zip
```

The check builds a separate workspace from the current contents of tracked engine files, tests it and creates a [source archive](engine-archive.md). It includes all eight libraries, the counter, a lockfile, the pinned toolchain settings and the license. The archive leaves out the apps and the multiplexer. Extract it and run the counter commands above from `lil-engine/`.

## How the button works

The [counter](../Rust/engine/lil-ui/examples/counter/main.rs) implements [`App`](../Rust/engine/lil-ui/src/app.rs). The struct holds the count. `view` describes the current interface. `update` changes the count.

```rust
ui.button(ADD_BUTTON, button, "Add one", Add, style);
```

- `ADD_BUTTON` is a stable, nonzero ID. Keep it when the button moves. Each visible control and label needs its own ID.
- `button` is a rectangle in window points. The counter gets it from `column`. The number takes the remaining height after the button, hint and gaps.
- `Add` is the action. The button and the keyboard shortcut both return it. `App::ACTIONS` also gives it the public name `add`. You decide which actions a script may call.

To test a click, create a `Runtime`, ask for `bounds(ADD_BUTTON)` and send a press and release inside that rectangle. To test the action without the pointer, call `runtime.command(Duration::ZERO, "add")`. The counter test compares the results from the pointer, keyboard, CLI and MCP.

## Use a Mac button

In the counter’s `main`, add `.system_style()` after `Window::new("Counter", 320., 272.)`. This puts the title bar above the content. In `view`, replace the `ui.button` line with the following code.

```rust
if ui.system_style().is_some() {
    ui.system_button(
        ADD_BUTTON,
        button,
        lil_ui::Control::button("Add one", Add),
        lil_ui::ButtonFace::Prominent,
    );
} else {
    ui.button(ADD_BUTTON, button, "Add one", Add, style);
}
```

Run the counter again. AppKit draws the button on the Mac. The number and hint still use the colors you chose. In headless mode, `ui.system_style()` returns `None` and the counter uses the original button. Both versions keep the same ID and `Add` action.

To draw a header behind the title bar like Settings, use `.unified_titlebar()` in place of `.system_style()`. Leave the top-left 84 × 44 points clear for the window buttons. The [Mac guide](macos.md#choose-a-window-layout) covers both layouts, system colors, switches, segmented controls and search.

## Draw a custom control

[`Ui::custom`](../Rust/engine/lil-ui/src/ui.rs) lets you paint a button, switch or choice with [scene primitives](../Rust/engine/lil-scene/src/lib.rs). To draw a star that increments the count, replace the original `ui.button` line with this code. If you tried the Mac button, replace the entire `if` block.

```rust
use lil_ui::{Control, Icon};

ui.custom(ADD_BUTTON, button, Control::button("Add one", Add), move |scene, state| {
    let border = if state.input.focused { 2. } else { 0. };
    scene.quad(state.rect, state.background(style.fill), 10., border, style.focus);
    scene.icon(Icon::Star, state.rect.inset(10.), style.text);
});
```

The painter receives the original rectangle even when it’s partly clipped. The engine clips drawing, clicks and accessibility bounds together. It keeps the painter until the next view change, so capture any colors or labels it needs by value. Moving the pointer can update shading without rerunning `view`.

For a system glyph, see [how Settings draws a chevron with a portable fallback](macos.md#draw-symbols-and-use-glass). Use `scene.symbol` inside a custom painter and `ui.symbol` in the rest of the view.

## Try the standalone apps

Run each command from `Rust/`. The examples keep changes in memory. Closing Notes discards what you type. The [example app guide](https://lil.tech/docs/examples) links each UI Playground topic to its component documentation.

| Command | Try this |
| --- | --- |
| `cargo run --offline -p lil-ui-playground` | Search for a control with ⌘F. Try a case and use **Copy code** to copy its Rust snippet. |
| `cargo run --offline -p lil-playground` | In the spring playground, catch the moving puck, throw it back and scrub the replay. |
| `cargo run --offline -p lil-calculator` | Enter `12 + 3 =`. Press `=` again to repeat the addition. |
| `cargo run --offline -p lil-settings` | From **General**, choose **Layout** and turn on **Compact spacing**. Open **Changed Settings** to review it. |
| `cargo run --offline -p lil-files` | Drag a row into Pinned here. Change the sort order and jump back to the pin. |
| `cargo run --offline -p lil-notes` | Select some text and resize the window until the selection wraps. |

To open [UI Playground](../Rust/apps/lil-ui-playground/) directly to the context menu examples, run this command.

```sh
cargo run --offline --locked -p lil-ui-playground -- --action menus
```

Press ⌘F, type `Nested submenus` in the sidebar and press Return. Right-click the example and choose **Color → Warm → Orange**. The target now reads **Warm · Orange**. Scroll to try another example or use Page Up and Page Down to move between them. See the [context menu guide](https://lil.tech/docs/components/context-menu) or [open the same example from a script](apps.md#open-a-gallery-case).

Settings switches to a single searchable form below 620 points wide. Your preferences stay in memory until you close the window. [Try the live CLI](macos.md#try-settings) to change a switch from the terminal.

Files starts with 100,000 generated entries. To browse a real folder read-only, use `cargo run --offline -p lil-files -- --directory ./engine`. Pinning only changes the current session.

Append `-- --help` to any command in the table for run modes. The [verification guide](experiments/standalone.md) covers snapshots, replay and native checks. To browse the public API locally, run `cargo doc --offline -p lil-ui --open`.
