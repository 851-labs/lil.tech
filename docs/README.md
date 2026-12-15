# lil.tech

The [Rust workspace](../Rust/) has three parts. [`engine/`](../Rust/engine/) contains the reusable crates, [`apps/`](../Rust/apps/) contains the apps we build with them, and [`multiplexer/`](../Rust/multiplexer/) manages the desktop window, tabs and panes.

## lil cargos

These are the Rust crates you can use to build a native app. You can use [a spring](../Rust/engine/lil-motion/src/lib.rs) on its own or draw a whole window with [lil-scene](../Rust/engine/lil-scene/src/lib.rs) and [lil-macos](../Rust/engine/lil-macos/src/lib.rs). The plan is to provide a standard set of controls and let you draw your own with the same primitives. Someone adding support for another OS should be able to write a backend without changing the app.

## lil apps

Apps can ship as binaries. We also want you to have the source so you or your agent can change how an app works while you use it. In the [sample inbox](experiments/mail-filter.md), you can edit the filter while writing a reply. The list updates and your draft stays put.

## lil desktop

`lil` is the desktop multiplexer. It runs apps in panes, groups panes into tabs and gives you and your agents the same [workspace commands](commands.md). Try closing a pane before it finishes opening. Focus moves immediately and the panes keep moving.

## lilOS

We haven’t decided what lilOS will be yet.

## What runs today

The Rust workspace builds **offline with zero third-party dependencies**. [lil-session](../Rust/multiplexer/lil-session/src/lib.rs) handles workspace actions and time, [lil-layout](../Rust/multiplexer/lil-layout/src/workspace.rs) calculates pane geometry and [lil-motion](../Rust/engine/lil-motion/src/lib.rs) moves the springs. All three run headless.

On macOS, [AppKit](research/appkit.md) opens the window, Core Text lays out text and Metal draws the frame. We [compared the output](experiments/native-rendering.md#comparison-with-the-prototype) with the original [GPUI prototype](research/gpui.md). The inbox is a local example. We haven’t built the app store yet.

## Start here

| Page | What it covers |
| --- | --- |
| [Roadmap](roadmap.md) | What we're building, in order, from the first native window to editing a running app. |
| [Engine plan](engine-plan.md) | How to go from one interaction to a headless test, an offscreen frame and a real window. |
| [Crates and modules](architecture.md) | Which code belongs in the window, what a headless session owns and how to try a different spring solver. |
| [Publishing lil cargos](publishing.md) | Read the API docs locally and check what a release to crates.io would include. |
| [Apps and agents](apps.md) | How a button, the CLI and an MCP tool can share an operation, and how to edit an app while it runs. |
| [Workspace commands](commands.md) | Open a tab, split a pane and read the layout from a script. |
| [Research](research/README.md) | 16 projects, with source links, trade-offs and examples. |
| [Pane and tab behavior](experiments/behavior.md) | Run the headless tests for interrupted motion, focus, keyboard input and dragging. |
| [Native rendering](experiments/native-rendering.md) | Draw the same scenes directly with Metal at 1× and 2×. |
| [Swapping the spring solver](experiments/spring-solvers.md) | A second solver passed every spring test. Why did a pane disappear during a tab drag? |
| [Editing a mail filter](experiments/mail-filter.md) | A small Rust experiment that keeps the previous filter running if an edit breaks the build. |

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

On a logged-in Mac, run `python3 Rust/check-native.py` from the repository root to [check the window and its clients](commands.md#control-the-sample-inbox). It builds offline and runs the AppKit, CLI, MCP and editable inbox tests in parallel. The windows stay hidden. This check runs separately from the hook.

GitHub accepts direct pushes from anyone with write access. The hook runs only in clones that enable it. GitHub Actions still handles [site deployments](../.github/workflows/main.yml) and [preview deployments](../.github/workflows/pr.yml) for pull requests.

## How the window draws a frame

1. **Read input in order.** Several mouse moves can arrive between frames. Keep each timestamp so we can [estimate the tab’s speed](research/chenguini.md#how-the-flick-demo-picks-a-corner) when you let go.
2. **Advance motion to the input time.** A spring has a position, velocity and target. When you close a sidebar halfway through opening it, the target changes. The sidebar can keep opening briefly as it slows down. [Rune](research/rune.md#interrupting-an-animation) and [SwiftUI](research/swiftui.md#reversing-a-spring) show how this works.
3. **Calculate what’s visible.** Grab a tab where it appears, keeping the distance from the pointer to its edge. Navigate by keyboard using the [settled layout](../Rust/multiplexer/lil-layout/src/workspace.rs). Moving a [focus ring](research/flutter.md#repainting-a-focus-ring) can reuse the text underneath. Resizing a pane can [change the line breaks](research/pretext.md#what-can-change-when-the-height-stays-the-same).
4. **Draw on demand.** Request another frame while something moves. Once the last spring settles and there’s no pending drawing, wait for input. Start by drawing the full frame and measure before adding partial repaints.

## What to test next

- Try the [tab drag](experiments/behavior.md#drag-a-tab-or-a-divider) in a real window. How much do delays delivering input affect the release?
- When two [moving panes swap places](research/rune.md#swapping-two-panes-while-theyre-moving), their slots can also be moving. We account for both velocities so a pane’s edge keeps moving through the swap.
- Try a long thread with several visible messages. In the [single-message test](experiments/native-rendering.md#how-much-time-does-text-layout-take), changing the width took about 0.17 ms of CPU time. [Handwired](research/handwired.md#which-details-should-we-borrow) shows one way to handle wrapping during a resize.
