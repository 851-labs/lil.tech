[Engine notes](README.md) / [Crate map](architecture.md)

# A general-purpose Rust UI engine

We want someone to build a native app in an afternoon. They should be able to start in an empty directory, add the libraries they need, and run the same app in a window or a test. An agent should be able to discover the actions the author exposes and call them without guessing where to click.

**Work on the multiplexer is paused.** We already have an AppKit window, a Metal renderer, Core Text, interruptible springs and [a working desktop prototype](engine-plan.md). Most of the code for handling controls still lives in the desktop and Mail. Even a button needs separate drawing, hit testing, keyboard handling and accessibility code.

## How we'll tell whether the API works

Build five standalone apps under [Rust/apps](../Rust/apps/). Each one uses public libraries from [Rust/engine](../Rust/engine/). No app can import the multiplexer. If an app needs to understand AppKit to draw an ordinary button, there's still work to do in the engine.

| Order | App | What a developer should get from the engine |
| --- | --- | --- |
| 1 | [Calculator](#1-calculator) | Resizable layouts, buttons, focus and shared actions |
| 2 | [Settings](#2-settings) | Controls that keep their state when the view changes |
| 3 | [File browser](#3-file-browser) | Scrolling, selection, large collections, icons and drag gestures |
| 4 | [Notes](#4-notes) | Text input, selection, undo and editing while the window resizes |
| 5 | [Animation playground](#5-animation-playground) | Direct manipulation, interruptible motion and a way to inspect a frame |

## 1. Calculator

Enter `12 + 3 =` with the mouse, the keyboard and a script. All three paths should produce `15` through the same operation. A person adding a new key should only need to describe what it does and where it goes.

- [ ] Lay out rows, columns and a keypad with a wide zero key. Check shared edges, tiny windows and fractional sizes.
- [ ] Give each control a stable identity. Share its bounds across drawing, hit testing and accessibility. Drag out of a pressed key, then release. It should do nothing.
- [ ] Support Tab, Shift-Tab, keyboard activation and accessibility actions. Removing or disabling a focused control must cancel any pending press.
- [ ] Drive a window and a headless session from the same app. List the available commands. Reject an unknown command and keep the session running.

The [Clay](research/clay.md), [Dear ImGui](research/dear-imgui.md) and [AccessKit](research/accesskit.md) notes explain the layout, identity and accessibility trade-offs.

## 2. Settings

Filter a list of preferences, change one with the keyboard, then clear the filter. The changed value should still be there. Focus should follow the original control as it moves.

- [ ] Build reusable switches, a choice control, a text field and disabled controls. Check focus order, accessible labels, values and changes to the list.
- [ ] Keep application data separate from transient press, hover, focus and editor state. A theme change should reach all controls.
- [ ] Distinguish a change to the view from a visual update. Moving a highlight should reuse the last layout. An idle app should stop requesting frames.

See [SwiftUI](research/swiftui.md) on identity and [Jetpack Compose](research/jetpack-compose.md) on avoiding unnecessary layout.

## 3. File browser

Open a folder, move through it with the arrow keys and scroll a selected row out of view and back. Use a generated directory listing to run the same test without depending on anyone's files.

- [ ] Lay out only the visible rows and a small margin. Check a list of 100,000 items and record how many rows the app builds.
- [ ] Keep selection by identity across sort, filter and resize. Scroll to reveal the keyboard selection.
- [ ] Draw reusable icons or images. Handle a drag and cancellation without changing files on disk.

See [Flutter](research/flutter.md) on repainting and [Vello](research/vello.md) on drawing paths.

## 4. Notes

Type a paragraph, select a word and narrow the window until the word wraps. Keep the selection, caret and undo history. A redraw should leave a composition in progress alone.

- [ ] Support multiline editing with native text input, clipboard, selection and undo. Include emoji, non-Latin text and marked text in tests.
- [ ] Measure a paragraph at different widths. Reuse measurements where possible and check that hit testing follows the new line breaks.
- [ ] Offer explicit app operations for reading and changing an example note. Reject a stale edit. Avoid publishing the user's text through unrelated status or diagnostic commands.

See [AppKit](research/appkit.md), [Pretext](research/pretext.md) and [apps and agents](apps.md).

## 5. Animation playground

Catch a moving object, drag it, then release it toward a new target. Slow down the replay to inspect the instant when the target changes.

- [ ] Keep position and velocity when a target changes. Sample at the event time, including between frames. Settle immediately when Reduce Motion is enabled.
- [ ] Share gesture tracking between the file browser and playground. Handle cancellation, release velocity and long gaps between frames.
- [ ] Replay identical inputs at 60 and 120 Hz. Inspect control bounds, focus, active motion and redraw counts without a display.

See [Chenguini](research/chenguini.md), [Handwired](research/handwired.md) and [Rune](research/rune.md).

## Before handing the engine to another developer

- [ ] Build a small app outside this workspace from a documented example. Run it offline with no third-party crates. Check that the engine builds without any app or multiplexer source.
- [ ] Keep the window backend replaceable. Test portable logic without AppKit or Metal and render the same scene on macOS at 1× and 2×. Report native test coverage separately.
- [ ] Expose the same opt-in actions through the UI, CLI, headless tests and MCP. Verify discovery, invalid inputs and equivalent results. Keep raw drawing available to custom controls.
- [ ] Document the public APIs, examples, trade-offs, local checks and remaining platform limitations. Run the [release checks](publishing.md) before choosing a public version.

## What comes after these apps

Windows and Linux need native backends and tests on those systems. Measure real input latency and missed frames on hardware before making performance claims. The [source editing experiment](experiments/mail-filter.md) still runs trusted code. An app store needs isolated builds, permissions, updates and rollback before anyone runs third-party code.

We can revisit the multiplexer once these APIs work for independent apps. Its tab rules, split tree and workspace commands belong in [Rust/multiplexer](../Rust/multiplexer/).
