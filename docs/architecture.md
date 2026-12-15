[Engine notes](README.md) / [First app](getting-started.md) / [Roadmap](roadmap.md)

# Crates and modules

[`lil-ui`](../Rust/engine/lil-ui/src/lib.rs) is the simplest way to build an app. It re-exports the common types and runs the app in a window or headless. You can also depend on an individual library. A spring simulation only needs `lil-motion`.

- [Where the code goes](#where-the-code-goes)
- [From input to a frame](#from-input-to-a-frame)
- [Platform adapters](#platform-adapters)
- [Native windows and editable apps](#native-windows-and-editable-apps)
- [When to split a crate](#when-to-split-a-crate)
- [Why separate the session?](#why-separate-the-session)
- [Selecting a tab](#selecting-a-tab)
- [Trying a different spring solver](#trying-a-different-spring-solver)
- [Rust projects worth reading](#rust-projects-worth-reading)

## Where the code goes

The [workspace](../Rust/Cargo.toml) has three folders. Engine code can depend on other engine crates, the standard library and the OS. The [isolation test](../Rust/tests/standalone.py) checks the dependency declarations and builds a counter without any sources from `apps/` or `multiplexer/`.

```text
Rust/
├── engine/
│   ├── lil-ui/           App callbacks, runtime, controls and window entry point
│   ├── lil-actions/      Typed action catalog, CLI and MCP
│   ├── lil-arrange/      Rows, columns, grids and virtual lists
│   ├── lil-geometry/     Rectangles, hit testing, axes and directions
│   ├── lil-input/        Focus, keyboard activation, pointer capture and drags
│   ├── lil-motion/       Springs and timestamps
│   ├── lil-scene/        Shapes, icons, text and clips for one frame
│   └── lil-macos/        AppKit, accessibility, native editing, Core Text and Metal
├── apps/
│   ├── lil-calculator/     Decimal arithmetic, keypad and shortcuts
│   ├── lil-settings/       Filtering, themes, switches and choices
│   ├── lil-files/          Folder model, selection, virtual rows and pins
│   ├── lil-notes/          Document identity, revisions and text editing
│   ├── lil-playground/     Spring motion, dragging, retargeting and replay
│   ├── lil-ui-playground/  Live component examples and Rust snippets
│   └── lil-mail/           Earlier experiment with editable source in a pane
└── multiplexer/
    ├── lil-app/          Desktop executable and workspace commands
    ├── lil-session/      Desktop event timing, command routing and held keys
    └── lil-layout/       Split panes and tab movement
```

For example, [`lil-arrange`](../Rust/engine/lil-arrange/src/lib.rs) distributes space between children. [Files](../Rust/apps/lil-files/src/view.rs) decides how wide a column needs to be to show a size. [`lil-layout`](../Rust/multiplexer/lil-layout/src/workspace.rs) owns the desktop’s rules for splitting a pane. An app can use rows and columns without bringing in those rules.

The [documentation site](https://lil.tech/docs) combines [Markdown guides](site/) with the Rust API reference. Its [build script](../Web/site/docs/build.ts) reads the engine’s rustdoc output and compiles the [interactive spring](../Web/site/spring/) to WebAssembly.

## From input to a frame

Take a switch in [Settings](../Rust/apps/lil-settings/src/view.rs). The control has an ID, a rectangle, an accessible label, a value and an action. The ID stays attached to the setting when it moves in a sorted list.

1. The host translates the OS event into [`Event`](../Rust/engine/lil-ui/src/app.rs) with the elapsed time since launch. [`Runtime`](../Rust/engine/lil-ui/src/runtime.rs) advances motion to that instant. Late events use the last timestamp.
2. The app can handle the event directly, for example to scroll or drag. For ordinary clicks, [`lil-input`](../Rust/engine/lil-input/src/lib.rs) remembers which control was pressed. Releasing outside it cancels the click. Tab moves focus. Space, Return and accessibility activation can run the same action.
3. [`App::update`](../Rust/engine/lil-ui/src/app.rs) changes the setting. The runtime asks `view` for the new controls, then keeps or clears focus and capture by ID. A new [CLI or MCP request](apps.md) can reach the same code through `invoke`.
4. The host asks for a [scene](../Rust/engine/lil-scene/src/lib.rs) at the next display time. Commands are in paint order. A clipped control keeps its original geometry for drawing and only its visible area receives clicks.
5. The host draws the frame and checks `needs_frame()`. While something moves, it schedules another frame. Once motion settles and the last change has been drawn, the display link can pause.

**What happens on hover?** The [UI builder](../Rust/engine/lil-ui/src/ui.rs) keeps the last layout and the painters. Hover and press shading use keyed springs and can redraw that layout without running `view`. A successful app action, resize or changing app animation can rebuild the view. The renderer still draws a whole frame. Files limits the number of rows it constructs, and the Mac renderer caches text.

**Where does animation run?** The CPU samples [springs](../Rust/engine/lil-motion/src/animations.rs) on the window thread. To reverse motion at 65 ms, sample at 65 ms and change the target while preserving position and velocity. Metal draws the result. A slow app callback can still delay the next frame. The [spring playground tests](../Rust/apps/lil-playground/src/tests.rs) substitute exact timestamps for a display clock.

## Platform adapters

A new backend can depend on `lil-ui` with `default-features = false`. Create a `Runtime` with the app and the window dimensions. Use the same monotonic clock for input and display timestamps. The [portable host test](../Rust/engine/lil-ui/tests/backend.rs) shows how to drive this from another crate.

| Host responsibility | Public API | Mac implementation |
| --- | --- | --- |
| Deliver input and preferences | `input`, `set_reduced_motion`, `viewport` | [AppKit event adapter](../Rust/engine/lil-ui/src/window/macos.rs) |
| Request a frame | `Reply::redraw` and `needs_frame` | [AppKit window and display link](../Rust/engine/lil-macos/native/window.m) |
| Draw the current content | `draw` or `draw_with`, then `Scene::commands` | [Metal renderer](../Rust/engine/lil-macos/src/metal.rs) |
| Position native controls | `draw_hosted`, `system_widgets` and `system_controls().clip(id)` | [AppKit controls](../Rust/engine/lil-macos/native/controls.m) |
| Wrap text with system fonts | `DrawOptions::paragraph` | [Core Text paragraph painter](../Rust/engine/lil-ui/src/window/macos/paragraph.rs) |
| Manage editing and composition | `native_editors`, `focused`, `Event::Edit` | [Single-line field](../Rust/engine/lil-macos/native/field.m) and [document editor](../Rust/engine/lil-macos/native/editor.m) |
| Present context menus | `system_controls().menu_entries()` and `activate_menu` | [AppKit menu items](../Rust/engine/lil-macos/native/controls.m) |
| Copy plain text | `take_clipboard_text` | [Window clipboard handler](../Rust/engine/lil-ui/src/window/macos.rs) |
| Expose accessible controls | `elements`, `focused` and `Input::Activate(id)` | [Standalone accessibility group](../Rust/engine/lil-macos/src/access.rs) |

On macOS, `draw_hosted` leaves native controls out of the scene. The [host](../Rust/engine/lil-ui/src/window/macos.rs) uses the same layout to position AppKit views and draw the canvas. The [Metal renderer](../Rust/engine/lil-macos/native/metal.m) commits the command buffer and waits for the queue to schedule it. It then presents the drawable in the [Core Animation transaction](https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction) that moves the views.

For a host with native text widgets, set `DrawOptions::native_editors`. The scene then leaves space for one focused single-line field and one mounted document. If a shortcut changes documents and someone immediately types, both events may arrive before the next display refresh. [The rapid typing test](../Rust/tests/rapid.m) covers that case.

`lil-ui` uses [`WindowOptions::defer_layout_until_frame`](../Rust/engine/lil-macos/src/window.rs) so values and focus can change during input while placement waits for the frame. Each editor has a full `frame` for text layout and visible `bounds` for clipping. This keeps a partly hidden document from wrapping its lines again as the user scrolls.

The host has access to actual user text. Use `elements` or `inspect` for routine diagnostics and keep private text out of control names. [Editor revisions](../Rust/engine/lil-ui/src/ui.rs) distinguish an external replacement from ordinary typing. AppKit keeps selection and undo while the mounted document stays the same.

## Native windows and editable apps

Today `Window::run` opens one macOS window. A different OS needs its own event loop, renderer, text system, input method support and accessibility bridge. The app model and portable controls can stay the same. The [checks](experiments/standalone.md) distinguish cross-compilation from running an actual window.

[`Ui::custom`](getting-started.md#draw-a-custom-control) lets an app supply a different appearance for a button, toggle or choice. For interactive graphics, the [spring playground](../Rust/apps/lil-playground/src/main.rs) receives pointer events and controls its own springs. For complete control over the drawing commands, start with `lil-scene`.

[UI Playground](../Rust/apps/lil-ui-playground/src/view.rs) pairs live examples with Rust snippets. Sidebar search, Page Up, Page Down and [script commands](apps.md#open-a-gallery-case) all use the same [scroll position](../Rust/apps/lil-ui-playground/src/sections.rs). In [Different menus per trigger](../Rust/apps/lil-ui-playground/src/pages/menus.rs), each target has its own menu owner and commands, so choosing a color leaves the shape unchanged.

**Copy code** queues the selected snippet. An interactive Mac window writes it to the clipboard. A [headless test](../Rust/apps/lil-ui-playground/src/tests.rs) can read the request once with `Runtime::take_clipboard_text`.

[Mail](experiments/mail-filter.md) is an earlier experiment in the desktop. It recompiles a trusted Rust file and keeps the previous filter running if the edit fails. The standalone apps have no general hot reload or store. [Apps and agents](apps.md#editing-an-installed-app) describes what remains.

## When to split a crate

| What do we want to change? | Where I’d start |
| --- | --- |
| Compare two ways to estimate drag speed | Two private functions with the same input samples. Replay one drag through both. |
| Make a long file easier to read | Move related code into a private module. [Drag tracking](../Rust/engine/lil-input/src/drag.rs) lives next to button handling in `lil-input`. |
| Keep AppKit out of headless tests | Make the [native adapter](../Rust/engine/lil-ui/Cargo.toml) optional and run tests with `--no-default-features`. |
| Let multiple backends implement a service | Define the smallest trait the caller needs once we know how the implementations differ. |
| Speed up building after an edit | [Measure the build](https://doc.rust-lang.org/cargo/reference/timings.html) before splitting. A long chain of crates can leave each waiting for the previous one. |

Start with private helpers. Use [`pub(super)` or `pub(crate)`](https://doc.rust-lang.org/reference/visibility-and-privacy.html) when another module needs access. Keep the public names in `lib.rs`, as [`lil-ui`](../Rust/engine/lil-ui/src/lib.rs) does. If two crates keep needing each other’s private state, consider putting those modules back together.

## Why separate the session?

Hold the shortcut for Next Tab. The [window](../Rust/multiplexer/lil-app/src/view.rs) knows which key is down. The [session](../Rust/multiplexer/lil-session/src/lib.rs) decides whether a repeat counts. The [headless test](experiments/behavior.md#hold-next-tab) can send the same repeats without opening a window or copying that rule.

In the [original experiment](experiments/behavior.md#replay-helper), the same held shortcut selected tab 4 at 60 Hz and tab 3 at 120 Hz. The session now advances the animation to the time of the key before it checks how much of the active tab is visible. Both runs select tab 3.

The desktop has **one executable**. Here’s what each crate does when you press ⌘D.

| Crate | Responsibility |
| --- | --- |
| [lil-app](../Rust/multiplexer/lil-app/src/commands.rs) | Maps ⌘D to Split Right. The window, CLI and MCP can all request this action. |
| [lil-session](../Rust/multiplexer/lil-session/src/action.rs) | Advances to the event time and decides whether a held key should repeat the action. |
| [lil-layout](../Rust/multiplexer/lil-layout/src/workspace.rs) | Splits the focused pane, assigns focus and calculates where both panes appear as they move. |

Run `cargo test --locked --offline -p lil-session -p lil-layout` from `Rust/`. Cargo builds only those two crates plus `lil-geometry` and `lil-motion`. A change to the macOS renderer can’t break that build. To work on pane geometry alone, run `cargo test -p lil-layout`. The [test profile](../Rust/Cargo.toml) optimizes that crate because its tests replay thousands of edits.

The extra crates cost us separate manifests and public APIs. The strongest reason to keep them is the ability to run the desktop logic without the native window. Layout has a narrower job and its own test settings, so we keep it separate too. Smaller pieces like drag handling and the command palette stay modules.

### How Mail fits in

The [mail pane](experiments/mail-filter.md) is the first app that draws inside a pane. It keeps its draft and scroll position when you change tabs. [lil-mail](../Rust/apps/lil-mail/src/lib.rs) builds a single edited file on a worker thread. When the result arrives, the window checks that the pane is still open before accepting it.

The [desktop](../Rust/multiplexer/lil-app/src/mail.rs) knows which pane holds the inbox. It passes a rectangle and focus state to Mail and keeps its editor IDs separate from the command palette. [Mail](../Rust/apps/lil-mail/src/pane.rs) owns its messages and returns its own command results. Run `cargo tree -p lil-mail --features pane` on macOS. The full tree has just Mail, macOS, scene and geometry.

The `mail-demo` feature on `lil-app` is enabled by default so `--mail` works in a fresh checkout. Run `cargo tree -p lil-app --no-default-features -e normal` to see what ships in a build without the example.

<details>
<summary>Desktop prototype files</summary>

```text
Rust/multiplexer/
├── lil-app/
│   └── src/
│       ├── main.rs         Open the window and connect it to a session
│       ├── commands.rs     Map shortcuts to actions
│       ├── host.rs         Handle input, advance time and schedule redraws
│       ├── ipc.rs          Connect a local client to the open workspace
│       ├── ipc/server.rs   Queue socket requests and wake the window
│       ├── menu.rs         Lay out and draw the command palette
│       ├── palette.rs      Filter and select commands by stable ID
│       ├── workspace_palette.rs   Combine shortcuts and open tabs
│       ├── mail.rs         Draw the example inside its assigned pane
│       ├── mcp.rs          Pass the operation list and socket client to mcp.m
│       ├── scene.rs        Draw and hit-test the same pane and tab geometry
│       ├── view.rs         Translate events, draw a frame and request redraws
│       ├── viewport.rs     Share window dimensions with headless sessions
│       ├── theme.rs        Colors, fonts and spacing
│       ├── demo.rs         Play a scripted sequence of actions
│       └── offscreen.rs    Render pixels without showing the window
├── lil-session/
│   ├── src/
│   │   ├── lib.rs          Advance time, dispatch actions and handle repeats
│   │   ├── action.rs       Map actions to operations and decide which repeat
│   │   ├── catalog.rs      Describe the operations and parse their arguments
│   │   ├── control.rs      Run a command and describe the result
│   │   └── pointer.rs      Track a press or drag until release
│   └── tests/
│       ├── behavior.rs     Replay input through the public API
│       ├── control.rs      Check commands and their replies
│       └── selection.rs    Check selection by ID after a reorder or close
└── lil-layout/
    └── src/
        ├── lib.rs          Export the types callers need
        ├── tree.rs         Split weights, pane sizes and removal
        └── workspace.rs    Tabs, focus, pane operations and frame geometry
```

**The caller supplies time.** The [window clock](../Rust/multiplexer/lil-app/src/host.rs) measures time between key callbacks and redraws. A test supplies exact timestamps. For a close at 65 ms, the session advances motion to 65 ms, then closes the pane. Actions with the same timestamp run in arrival order. Reading a frame twice leaves the state alone.

Spring calculations run on the CPU, on the UI thread in the app. `session.advance_to(at)` returns whether the workspace is still moving. The window requests another frame while motion, slow mode or the demo needs one.

**Layout owns the rectangles.** A drag starts when input crosses the threshold. Layout then moves the tab and makes room for it. A frame describes where the tabs and panes are. The window decides how to draw them. We can test focus without a GPU, check clipping [offscreen](../Rust/multiplexer/lil-app/src/offscreen.rs) and measure latency in a real window.

</details>

## Selecting a tab

Suppose Mail moves from third to first. The numbered shortcut `Action::GoToTab(2)` still selects the third tab. A script that saved Mail’s `TabId` can follow it to its new position.

Read `session.workspace().tab_ids()` for the live tabs in bar order. A [click](../Rust/multiplexer/lil-session/src/pointer.rs) and a script both call [`session.select_tab(at, id)`](../Rust/multiplexer/lil-session/src/lib.rs). The session advances to the input time, then asks [layout](../Rust/multiplexer/lil-layout/src/workspace.rs) to select the tab.

- If Mail is open, the call returns `Ok(Selection { active_tab, focused_pane })`, even if Mail was already active. You can also read `session.selection()` at any time.
- If Mail closed, the call returns `Err(TabGone(id))`. The [tests](../Rust/multiplexer/lil-session/tests/selection.rs) check this while Mail is still shrinking in `session.workspace().frame()`.

A tab ID belongs to one workspace. In the [CLI](commands.md#control-an-open-window), the socket path chooses the window. The session then checks the ID against that workspace’s live tabs.

## Trying a different spring solver

The [spring](../Rust/engine/lil-motion/src/lib.rs) already has a small public API. Keep `Spring::step` in charge of stopping near the target. Extract the math into a private function with this signature.

```rust
fn sample(offset: f32, velocity: f32, dt: f32, params: SpringParams) -> (f32, f32)
```

We tried this in a temporary copy. Replacing the closed-form calculation with numerical integration took one file. The layout code and its callers stayed the same. Both versions passed the five spring tests. The alternative failed one of the 21 layout tests during a tab drag.

The pane that “vanished” was already about 28 points beyond the content area. A tiny rounding difference put its tab exactly at the cutoff where layout stops including it in the frame. The [experiment](experiments/spring-solvers.md) shows how to reproduce that result.

I’d keep the closed-form solver. It can advance over a long pause in one calculation. When we change it, I’d run both sets of tests. The spring tests check the math. The layout tests catch what happens when a rounded value changes a decision.

## Rust projects worth reading

| Project | Where to start |
| --- | --- |
| [rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/5de0062c43dce092a71373d1dd4b10d95c73bd98/docs/book/src/contributing/architecture.md#L205-L234) | The editor API uses editor concepts. The server translates them to the Language Server Protocol. We can do the same for workspace actions and MCP. |
| [memchr](https://github.com/BurntSushi/memchr/blob/9a179612d1a534ccd33546b9b21b44cc4ab3dfa6/src/memmem/mod.rs#L384-L425) | Follow `Finder` into its [internal searcher](https://github.com/BurntSushi/memchr/blob/9a179612d1a534ccd33546b9b21b44cc4ab3dfa6/src/memmem/searcher.rs#L33-L66). Callers can use one type while the library chooses an algorithm. |
| [ripgrep](https://github.com/BurntSushi/ripgrep/blob/3e85c6c148fdce38a99ceeb9d2780dc7b03b4a4f/crates/searcher/src/lib.rs#L7-L27) | A caller can supply its own matcher and decide where results go. Compare that with `memchr` when deciding who should choose an implementation. |
| [Alacritty](https://github.com/alacritty/alacritty/blob/3eb15387addf2861e07fbc02c3aa628725199333/alacritty_terminal/tests/ref.rs#L100-L132) | Its tests replay recorded input and compare terminal cells. We can compare pane IDs, focus and rectangles the same way. |
| [Xilem and Masonry](https://github.com/linebender/xilem/blob/1b91b693bf63ad5c182ec0968b31aa8ad06ac94b/ARCHITECTURE.md#L3-L16) | Compare the window backend with the [headless test harness](https://github.com/linebender/xilem/blob/1b91b693bf63ad5c182ec0968b31aa8ad06ac94b/masonry_testing/src/lib.rs#L11-L24). The harness can control time and send input. |
| [objc2](https://github.com/madsmtm/objc2/blob/7ae07cf7fd238026137ace8e62f94a43cab4870a/crates/objc2/src/rc/retained.rs#L12-L56) | Read how `Retained<T>` represents ownership of an Objective-C object before writing the AppKit bindings. |

For everyday Rust decisions, the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html) cover naming, errors, documentation and how much of a type to expose.
