# lil.tech

Use [lil-ui](../Rust/engine/lil-ui/) to build a native Rust app. It gives you controls, layout, drawing, input and a way to drive the app without opening a window. All eight [engine libraries](architecture.md) build offline with **zero third-party crates**.

Visit [lil.tech/docs](https://lil.tech/docs) for the quick start, component examples and Rust API reference.

## Start here

On a Mac with macOS 14 or later, Xcode and the [pinned Rust toolchain](../Rust/rust-toolchain.toml), run the spring playground from the repository root.

```sh
cd Rust
cargo run --offline --locked -p lil-playground
```

Click **Reverse**, catch the puck while it moves and throw it back. Scrub across the graph to read the velocity at any point.

For live controls and their Rust snippets, close the spring playground and open **UI Playground** from the same `Rust/` directory.

```sh
cargo run --offline --locked -p lil-ui-playground -- --action menus
```

Scroll to **Checkbox items** or press ⌘F and search for it in the sidebar. Right-click the example and choose **Bold**. Repeat with **Italic**. Both options stay checked. Click **Copy code** to copy the Rust snippet. The [context menu guide](https://lil.tech/docs/components/context-menu) explains how to use it in your app.

To try the engine without a window, send a calculation to Calculator.

```sh
printf 'digit-1\ndigit-2\nadd\ndigit-3\nequals\n' | cargo run --offline --locked -q -p lil-calculator -- --headless
```

The last reply should show `15`. The keypad, keyboard shortcuts, CLI and MCP all call the same calculator code.

| Page | What it covers |
| --- | --- |
| [Build your first app](getting-started.md) | Start with a counter in a fresh project, add your own drawing and run the six standalone apps. |
| [Roadmap](roadmap.md) | What each app tests and what’s still missing. |
| [Native macOS apps](macos.md) | How the apps share Rust actions with AppKit controls and what the Mac backend still needs. |
| [Crates and modules](architecture.md) | How input reaches the screen, where animation runs and how to supply a platform backend. |
| [Apps and agents](apps.md) | Discover actions, work with a running window and reject stale writes in Notes. |
| [Testing the engine](experiments/standalone.md) | Compare command results, native renders, text layout and replay at different frame rates. |
| [Publishing lil cargos](publishing.md) | Read the Rust API locally and check the eight packages before a release. |
| [Research](research/README.md) | How other frameworks handle the same problems, with source links and examples. |

## What runs today

### lil cargos

[`Rust/engine/`](../Rust/engine/) contains the reusable libraries. Use `lil-motion` alone to simulate springs, draw directly with `lil-scene` or start with `lil-ui` and its stock controls. You can replace a control’s drawing while keeping its focus, input and accessibility behavior. [macOS](../Rust/engine/lil-macos/) is the only native window backend so far.

### lil apps

[`Rust/apps/`](../Rust/apps/) contains Calculator, Settings, Files, Notes, the [spring playground](../Rust/apps/lil-playground/) and [UI Playground](../Rust/apps/lil-ui-playground/). They work independently of the desktop. The examples keep data in memory. Files can also browse a real directory read-only. The older [Mail experiment](experiments/mail-filter.md) shows how an agent can change a filter while a person writes a reply.

### lil desktop

[`Rust/multiplexer/`](../Rust/multiplexer/) holds the pane and tab manager. **Development is paused** while we work on the engine. You can still [run the prototype](#try-the-prototype) and try its [commands](commands.md). The experiments cover [pane and tab behavior](experiments/behavior.md), [native rendering](experiments/native-rendering.md) and [spring solvers](experiments/spring-solvers.md).

### lilOS

We haven’t decided what lilOS will be yet.

## Try the prototype

On macOS 14 or later with Xcode and the [pinned Rust toolchain](../Rust/rust-toolchain.toml) installed, run the demo from the repository root.

```sh
cd Rust
cargo run --offline --locked -p lil-app -- --demo
```

The [demo](../Rust/multiplexer/lil-app/src/demo.rs) starts after four seconds. Run `cargo run -p lil-app` from `Rust/` for an empty workspace. Try pressing ⌘D, then ⌘W while the split is still opening.

For a pane with working controls, run `cargo run -p lil-app -- --mail`. You can switch between fictional messages, type replies and click words after a resize. The [live filter example](experiments/mail-filter.md#try-it-in-a-pane) shows how to change what appears in that inbox while the window stays open.

To build just the window manager, run `cargo build -p lil-app --release --no-default-features`. This leaves out the [sample app](../Rust/apps/lil-mail/) and its commands.

| [Shortcut](../Rust/multiplexer/lil-app/src/commands.rs) | Action |
| --- | --- |
| ⌘K | Search workspace commands and open tabs |
| ⌘D / ⇧⌘D | Split right / down |
| ⌥⌘D / ⇧⌥⌘D | Split left / up |
| ⌘W / ⇧⌘W | Close the current pane / tab |
| ⌘T / ⌘1 through ⌘9 | Create a tab / select by position |
| ⌘[ or ⌘] | Focus the previous or next pane |
| ⇧⌘[ or ⇧⌘] | Select the previous or next tab |
| ⌥⌘ + arrow / ⌃⌘ + arrow | Focus a neighbor / resize a pane |
| ⇧⌘ + arrow / ⇧⌃⌘ + arrow | Swap panes / move a pane to the edge |
| ⇧⌥⌘ + left or right | Move a tab |
| ⇧⌘Return | Zoom a pane |
| ⇧⌘M / ⇧⌘P | Toggle slow motion / play or stop the demo |

Drag a divider to resize a split, or drag a tab past the middle of another tab to reorder them. You can grab a tab while it’s still moving.

## Local checks

On a new clone, install [Vite+](https://viteplus.dev/guide/) and the Rust toolchain, then run these commands once from the repository root.

```sh
vp install
git config --local core.hooksPath .githooks
```

The [pre-commit hook](../.githooks/pre-commit) checks staged whitespace and runs `vp check`. When a commit touches `Rust/` it also runs Rust formatting, Clippy and the workspace tests in parallel with the web checks. If you’ve staged only part of an edit, the hook checks a temporary copy of the staged files and leaves your edits alone.

Run `git hook run pre-commit` to check what you’ve staged. A failed check stops the commit. Push each working checkpoint to `main` with `git push origin main`.

Run `python3 -E Rust/check-engine.py` from the repository root to check the standalone apps. On a logged-in Mac with the WASI target installed, `python3 -E Rust/check-engine.py --native --wasi` adds hidden native windows and a second runtime. See the [setup instructions and coverage](experiments/standalone.md).

For the desktop, run `python3 -E Rust/check-native.py` on a logged-in Mac to [check the window and its clients](commands.md#control-the-sample-inbox). It builds offline and runs the AppKit, CLI, MCP and editable inbox tests in parallel. The windows stay hidden. Both test runners are separate from the hook.

GitHub accepts direct pushes from anyone with write access. The hook runs only in clones that enable it. GitHub Actions still handles [site deployments](../.github/workflows/main.yml) and [preview deployments](../.github/workflows/pr.yml) for pull requests.

## Build the docs site

Run these commands from the repository root. Install the Rust targets from inside `Rust/` so rustup uses the version pinned by the workspace.

```sh
pnpm install --frozen-lockfile
(cd Rust && rustup target add aarch64-apple-darwin wasm32-unknown-unknown)
pnpm --filter @lil/site test
pnpm --filter @lil/site preview
```

Open `/docs` on the local address printed by the preview server. Press ⌘K or Ctrl+K and search for a component, crate or method. For example, `Ui::context_menu` takes you to its Rust signature.

Edit a [guide](site/) in Markdown or change the Rust doc comment on an API. [The site builder](../Web/site/docs/build.ts) lists the guides in sidebar order, reads the public API from rustdoc and compiles the spring example to WebAssembly. Run `pnpm --filter @lil/site build` to refresh the preview after edits.

The [site tests](../Web/site/docs/tests.mjs) compile each guide’s Rust examples separately, so include the imports and helper types each one needs. The hook runs the docs build and tests when you stage a guide, the generator or the browser example.

## How the window draws a frame

When you click **Reverse**, Rust samples the spring at the time of the click and gives it a new target. Its position and velocity carry over. At the next display refresh, Rust samples the new motion and sends drawing commands to Metal.

A button changing color can reuse its layout. A narrower window can force text to wrap again. The runtime requests frames while something moves, then waits for input. The [walkthrough](architecture.md#from-input-to-a-frame) shows which parts of the app run in each case.
