[Engine notes](README.md) / [Desktop prototype](engine-plan.md)

# Crates and modules

The [Rust workspace](../Rust/Cargo.toml) has three folders. A crate’s location tells you who owns its behavior.

| Folder | What belongs here | Example |
| --- | --- | --- |
| [engine](../Rust/engine/) | Reusable building blocks, including platform backends | Measure a paragraph or draw a rectangle. |
| [apps](../Rust/apps/) | Apps we build with the engine | Keep a draft open while the inbox filter reloads. |
| [multiplexer](../Rust/multiplexer/) | The desktop window, tabs, panes and commands | Decide which pane gets the next key when you close a tab. |

An app can use the engine on its own. The desktop can host an app. Engine crates depend only on other engine crates, the standard library and OS APIs.

**On this page**

- [Why separate the session?](#why-separate-the-session)
  - [How Mail fits in](#how-mail-fits-in)
- [Where the code goes](#where-the-code-goes)
- [Selecting a tab](#selecting-a-tab)
- [Trying a different spring solver](#trying-a-different-spring-solver)
- [When to split a crate](#when-to-split-a-crate)
- [Native windows and editable apps](#native-windows-and-editable-apps)
- [Rust projects worth reading](#rust-projects-worth-reading)

## Why separate the session?

Hold the shortcut for Next Tab. The [window](../Rust/multiplexer/lil-app/src/view.rs) knows which key is down. The [session](../Rust/multiplexer/lil-session/src/lib.rs) decides whether a repeat counts. The [headless test](experiments/behavior.md#hold-next-tab) can send the same repeats without opening a window or copying that rule.

In the [original experiment](engine-plan.md#testing-the-timing) we selected tab 4 at 60 Hz and tab 3 at 120 Hz. The session now advances the animation to the time of the key before it checks how much of the active tab is visible. Both runs select tab 3.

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

## Where the code goes

To change a shortcut, start in [`commands.rs`](../Rust/multiplexer/lil-app/src/commands.rs). To change how it behaves when held, start in [`action.rs`](../Rust/multiplexer/lil-session/src/action.rs).

```text
Rust/engine/
├── lil-geometry/           Rectangles, intersections, axes and directions
├── lil-motion/             Springs, retargeting and when to stop
├── lil-scene/              Ordered shapes, text and nested clips for one frame
└── lil-macos/              AppKit window, display link, Core Text and Metal

Rust/apps/
└── lil-mail/
    ├── filter.rs           The editable message filter
    ├── examples/terminal/  Run the filter from a terminal
    └── src/
        ├── live.rs         Rebuild and check the filter after a save
        ├── pane.rs         Keep replies, selection and scroll position per message
        └── pane/paint.rs   Draw the inbox and reflow the open message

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

## When to split a crate

| What do we want to change? | Where I’d start |
| --- | --- |
| Compare two ways to estimate drag speed | Two private functions with the same input samples. Replay one drag through both. |
| Make a long file easier to read | Move related code into a private module. About half of [`workspace.rs`](../Rust/multiplexer/lil-layout/src/workspace.rs) is tests. |
| Keep AppKit out of headless tests | Give the session its own [dependency list](../Rust/multiplexer/lil-session/Cargo.toml). |
| Let multiple backends implement a service | Define the smallest trait the caller needs once we know how the implementations differ. |
| Speed up building after an edit | [Measure the build](https://doc.rust-lang.org/cargo/reference/timings.html) before splitting. A long chain of crates can leave each waiting for the previous one. |

Start with private helpers. Use [`pub(super)` or `pub(crate)`](https://doc.rust-lang.org/reference/visibility-and-privacy.html) when another module needs access. Keep the public names in `lib.rs`, as [`lil-layout`](../Rust/multiplexer/lil-layout/src/lib.rs) already does. If two crates keep needing each other’s private state, I’d put those modules back together.

## Native windows and editable apps

`lil-session` and `lil-layout` belong to the multiplexer. A reusable UI engine should be able to draw a mail app on its own, with no knowledge of tabs or split panes. I’d wait to create each new crate until we’re building the feature that needs it.

| When | What I’d add |
| --- | --- |
| The macOS window needs another OS service | Put the native calls in [`lil-macos`](../Rust/engine/lil-macos). Its `native` directory contains the Objective-C adapters. Rust owns the window logic, text masks and drawing commands. |
| The multiplexer and an app both need to draw text and controls | `lil-ui` with `controls`, `layout`, `text`, `paint`, `hit_test` and `accessibility` modules. The host converts pane rectangles into space for controls. |
| An agent connects to the host | [The CLI and MCP](commands.md) read the same action descriptions. A private socket selects the workspace. Finer permissions would belong in the host. |
| We bring up Windows or Linux | Add `lil-windows` or `lil-linux`. Each translates native events and draws the same portable commands. The executable chooses a backend. The session stays independent of the OS. |
| An edited app runs in a separate process | Start with the [mail filter](experiments/mail-filter.md). Extract `lil-protocol` when both programs need the same versioned requests, replies and errors. Keep app-specific actions such as `save_filter` in the app. |

The [Rust workspace](../Rust/Cargo.toml) uses the standard library, our crates and OS APIs. For live editing we also need to preserve state, check the new version and [keep the last working one available](apps.md#editing-an-installed-app).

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
