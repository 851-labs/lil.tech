[Engine notes](README.md)

# Building lil.tech

The first thing we want to run is the current tab and pane demo in a native window with **zero third-party dependencies**. The engine can use our Rust crates, the standard library and APIs shipped with the OS. The multiplexer is its first app. A second app should be able to draw a window without knowing what a tab is.

## 1. Make input predictable

- [x] Run the same [session](../Rust/crates/lil-session/src/lib.rs) in the window and in a test with a simulated clock.
- [x] Hold Next Tab at different refresh rates. Check which tab gets selected after every repeat.
- [x] Close a pane 65 ms into a split. Focus should move immediately, even as the pane shrinks.
- [x] Drag a tab, release it between frames and compare its direction and final position at 60 and 120 Hz.
- [x] Turn on Reduce Motion halfway through a split. Everything should settle without advancing the clock.

The [behavior tests](experiments/behavior.md) give us a way to check a new backend before we trust what we're seeing on screen.

## 2. Draw a frame offscreen

- [x] Share rectangles between layout and drawing. Record a frame as ordered shapes, labels and clips.
- [x] Draw the first rectangle into a [Metal texture](../Rust/crates/lil-macos/src/metal.rs) and read back its pixels.
- [x] Draw a split with rounded panes, labels, a divider and a focus ring. Check the same frame at 1× and 2×.
- [x] Replay the demo, tab drags and held keys. [Compare the same moments](experiments/native-rendering.md) with the GPUI prototype.

Start by drawing the full frame. If a moving focus ring makes a page of text expensive to draw, measure where the time goes before adding another cache.

## 3. Open our own window

- [x] Use AppKit for the window and events, Core Text for labels and Metal for rendering. Keep macOS calls behind a small interface.
- [x] Advance springs on the CPU on the UI thread. Ask for frames while things move. [Check that the window stops drawing at rest](experiments/native-rendering.md#when-the-window-stops-drawing) and wakes on the next input.
- [ ] Try the keyboard shortcuts, dragging, resizing, slow motion and the demo. Check a real display for missed frames and latency.
- [x] Remove GPUI once the replacement handles the prototype's interactions and replay tools.

Linux and Windows can implement their own window, text and graphics code later. [Crates and modules](architecture.md) explains which code is shared.

## 4. Build controls we can reuse

- [x] Open the command palette with ⌘K. Search, use the arrow keys or scroll, then press Return or click a result. Escape returns to the workspace.
- [x] Give [the field editor](experiments/native-rendering.md#input-and-accessibility) a stable identity and keep selection, marked text and undo across redraws.
- [x] Expose the filtered results to accessibility clients. A stale press must never run a different command.
- [x] Reuse the editor in the [mail pane](experiments/mail-filter.md#try-it-in-a-pane). Click a word after resizing enough to rewrap a line.

## 5. Give people and agents the same actions

- [x] Select a tab by ID from a test, a click and the CLI. Check it after a reorder and while it’s closing.
- [x] Use the same [workspace commands](commands.md) from a headless session, a running window and MCP. Compare the results after a split.
- [x] Run the same operations from the command palette. Check that each shortcut matches the command beside it.

The [app design](apps.md) covers discovery, permissions and how to check the result. Today a local client with access to the socket can run any workspace command.

## 6. Edit an app while it's running

- [x] Change the [mail filter](experiments/mail-filter.md) while a reply is open. Keep the editor and the reader’s scroll position while updating the list.
- [x] Keep the last working result on a build failure. Revert a successful change without touching the edited file.
- [x] Handle multiple saves during a build, including an editor replacing the original file.
- [x] Expose [Mail status, selection and rollback](commands.md#control-the-sample-inbox) to a local client without exposing the draft.
- [ ] Isolate third-party builds and apps before accepting untrusted source.

Before distributing apps, work through permissions, isolated builds, source updates, local edits and rollback. A store can then ship the same source a user or agent edits locally.

## How we work

For each change, describe the interaction, turn it into a test and implement it. Inspect pixels when they matter and measure timing in a real window. Run the [local checks](README.md#local-checks), commit a small working change and push it to `main`. Mark a step complete when someone else can reproduce it.
