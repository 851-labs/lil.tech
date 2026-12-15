[Engine notes](README.md) / [Crate map](architecture.md)

# A general-purpose Rust UI engine

The first milestone is complete. We used [eight libraries](architecture.md) to build the original five standalone apps. [UI Playground](#6-ui-playground) followed as a sixth app for trying controls and reading the Rust behind them. A separate Cargo project can depend on `lil-ui`, run in a Mac window and use the same input and actions in headless tests. There are no third-party crates.

[Build a counter](getting-started.md) to try the API. The [test guide](experiments/standalone.md) covers native windows, command results, text layout and the platforms we checked. **Work on the multiplexer is paused.**

## Native macOS apps

The [macOS plan](macos.md) covers native controls, materials and app layouts, then lists the remaining platform work and how to test it.

## How we tested the API

The standalone apps live in [Rust/apps](../Rust/apps/). Each depends directly on `lil-ui`. The [isolation test](../Rust/tests/standalone.py) rejects dependencies outside the engine, including optional ones. It also builds the counter in a temporary directory without the apps or desktop source.

| Order | App | What a developer should get from the engine |
| --- | --- | --- |
| 1 | [Calculator](#1-calculator) | Resizable layouts, buttons, focus and shared actions |
| 2 | [Settings](#2-settings) | Controls that keep their state when the view changes |
| 3 | [File browser](#3-file-browser) | Scrolling, selection, large collections, icons and drag gestures |
| 4 | [Notes](#4-notes) | Text input, selection, undo and editing while the window resizes |
| 5 | [Spring playground](#5-spring-playground) | Direct manipulation, interruptible motion and a way to inspect a frame |
| 6 | [UI Playground](#6-ui-playground) | Searchable component examples with live controls and Rust snippets |

## 1. Calculator

Enter `12 + 3 =` with the mouse, the keyboard and a script. All three paths should produce `15` through the same operation. A person adding a new key should only need to describe what it does and where it goes.

- [x] Lay out rows, columns and a keypad with a wide zero key. Check shared edges, tiny windows and fractional sizes.
- [x] Give each control a stable identity. Share its bounds across drawing, hit testing and accessibility. Drag out of a pressed key, then release. It should do nothing.
- [x] Support Tab, Shift-Tab, keyboard activation and accessibility actions. Removing or disabling a focused control must cancel any pending press.
- [x] Drive a window and a headless session from the same app. List the available commands. Reject an unknown command and keep the session running.

The [calculator tests](../Rust/apps/lil-calculator/src/tests.rs) compare all four ways to press a key, including accessibility. The [layout tests](../Rust/engine/lil-arrange/tests/arrange.rs) cover constrained grids and the [input tests](../Rust/engine/lil-input/tests/buttons.rs) cover canceled presses.

The [Clay](research/clay.md), [Dear ImGui](research/dear-imgui.md) and [AccessKit](research/accesskit.md) notes explain the layout, identity and accessibility trade-offs.

## 2. Settings

Filter a list of preferences, change one with the keyboard, then clear the filter. The changed value should still be there. Focus should follow the original control as it moves.

- [x] Build reusable switches, a choice control, a text field and disabled controls. Check focus order, accessible labels, values and changes to the list.
- [x] Keep application data separate from transient press, hover, focus and editor state. A theme change should reach all controls.
- [x] Distinguish a change to the view from a visual update. Moving a highlight should reuse the last layout. An idle app should stop requesting frames.

The [Settings tests](../Rust/apps/lil-settings/src/tests.rs) check focus and count view updates. The [rapid typing test](../Rust/tests/rapid.m) sends a second key before AppKit draws the next frame.

See [SwiftUI](research/swiftui.md) on identity and [Jetpack Compose](research/jetpack-compose.md) on avoiding unnecessary layout.

## 3. File browser

Open a folder, move through it with the arrow keys and scroll a selected row out of view and back. Use a generated directory listing to run the same test without depending on anyone's files.

- [x] Lay out only the visible rows and a small margin. Check a list of 100,000 items and record how many rows the app builds.
- [x] Keep selection by identity across sort, filter and resize. Scroll to reveal the keyboard selection.
- [x] Draw reusable icons or images. Handle a drag and cancellation without changing files on disk.

With 100,000 entries and a 450-point list, [Files](../Rust/apps/lil-files/src/browser.rs) builds 14 rows at the top, 16 in the middle and 14 at the bottom. It still keeps the directory listing in memory. The [gesture tests](../Rust/apps/lil-files/src/tests.rs) include canceling a scrollbar drag and interrupting a double-click.

See [Flutter](research/flutter.md) on repainting and [Vello](research/vello.md) on drawing paths.

## 4. Notes

Type a paragraph, select a word and narrow the window until the word wraps. Keep the selection, caret and undo history. A redraw should leave a composition in progress alone.

- [x] Support multiline editing with native text input, clipboard, selection and undo. Include emoji, non-Latin text and marked text in tests.
- [x] Measure a paragraph at different widths. Reuse measurements where possible and check that hit testing follows the new line breaks.
- [x] Offer explicit app operations for reading and changing an example note. Reject a stale edit. Avoid publishing the user's text through unrelated status or diagnostic commands.

The [editor tests](../Rust/engine/lil-macos/tests/editor.m) cover native selection and composition. [Paragraph tests](../Rust/engine/lil-macos/tests/paragraph.rs) compare cached and fresh layouts after a resize. [Notes](../Rust/apps/lil-notes/src/tests.rs) exercises stale writes and late input. Notes are in memory and disappear when the app closes.

See [AppKit](research/appkit.md), [Pretext](research/pretext.md) and [apps and agents](apps.md).

## 5. Spring playground

Catch a moving object, drag it, then release it toward a new target. Slow down the replay to inspect the instant when the target changes.

- [x] Keep position and velocity when a target changes. Sample at the event time, including between frames. Settle immediately when Reduce Motion is enabled.
- [x] Share gesture tracking between the file browser and playground. Handle cancellation, release velocity and long gaps between frames.
- [x] Replay identical inputs at 60 and 120 Hz. Inspect control bounds, focus, active motion and redraw counts without a display.

The [replay tests](../Rust/apps/lil-playground/src/tests.rs) compare six simulated refresh rates between 30 and 240 Hz. On Mac, a [queued drag test](../Rust/engine/lil-macos/tests/window.m) checks that the delay between samples survives when several events arrive together.

See [Chenguini](research/chenguini.md), [Handwired](research/handwired.md) and [Rune](research/rune.md).

## 6. UI Playground

Open [UI Playground](../Rust/apps/lil-ui-playground/src/main.rs), find a control and compare its behavior with the Rust snippet below it. The [component guides](https://lil.tech/docs/examples) cover the same topics.

- [x] Find a component by name, Rust method or case title. Keep each example’s state when switching pages.
- [x] Scroll through live examples and step between them with Page Up and Page Down. Open a named example [from a script](apps.md#open-a-gallery-case).
- [x] Use **Copy code** to put the displayed snippet on the clipboard. Check that the request excludes text typed into the example.

The [gallery tests](../Rust/apps/lil-ui-playground/src/tests.rs) exercise scrolling, case selection, focus and clipboard requests. The [menu examples](../Rust/apps/lil-ui-playground/src/pages/menus.rs) cover independent checkboxes, mixed states, submenus and disabled commands.

## Before handing the engine to another developer

- [x] Build a small app outside this workspace from a documented example. Run it offline with no third-party crates. Check that the engine builds without any app or multiplexer source.
- [x] Keep the window backend replaceable. Test portable logic without AppKit or Metal and render the same scene on macOS at 1× and 2×. Report native test coverage separately.
- [x] Expose the same opt-in actions through the UI, CLI, headless tests and MCP. Verify discovery, invalid inputs and equivalent results. Keep raw drawing available to custom controls.
- [x] Document the public APIs, examples, trade-offs, local checks and remaining platform limitations. Run the [release checks](publishing.md) before choosing a public version.

To repeat the handoff, [export the source](getting-started.md#take-just-the-engine). The [platform tests](../Rust/engine/lil-ui/tests/backend.rs) drive the runtime through its public API. The [CLI and MCP tests](../Rust/tests/actions.py) compare results for every action the apps advertise. We packaged the eight libraries in a temporary release rehearsal. The crates are still unpublished.

## What comes after these apps

The next tests should address the gaps we still have.

- **Native editing and accessibility.** Check VoiceOver and real input methods with a person. The [Mac adapter](../Rust/engine/lil-ui/src/window/macos.rs) currently manages one window, one multiline document and the focused single-line field.
- **Performance.** Measure input latency, missed frames and idle energy on actual displays. A timing test for the spring math can’t tell us when the user saw a frame.
- **Platform support.** Linux and Windows still need native backends and testing on those systems. We’ve linked the headless apps for both.
- **App distribution.** The [source editing experiment](experiments/mail-filter.md) runs trusted code. An app store needs isolated builds, permissions, updates and rollback before running third-party code.

The multiplexer’s tab rules, split tree and workspace commands stay in [Rust/multiplexer](../Rust/multiplexer/).
