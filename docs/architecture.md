[Engine notes](README.md) / [Engine plan](engine-plan.md)

# Crates and modules

We have three crates. I’d add one, **`lil-session`**, so the window and a headless test can run the same interaction. We can try different spring solvers, drag gestures and tab layouts inside those four crates.

I’d use **modules** to separate code that changes for different reasons. I’d make a **crate** when another program needs to use that code on its own, or when we want Cargo to enforce which dependencies it can use.

**On this page**

- [Why add a fourth crate?](#why-add-a-fourth-crate)
- [Where the code goes](#where-the-code-goes)
- [Selecting a tab](#selecting-a-tab)
- [Trying a different spring solver](#trying-a-different-spring-solver)
- [When to split a crate](#when-to-split-a-crate)
- [Native windows and editable apps](#native-windows-and-editable-apps)
- [Rust projects worth reading](#rust-projects-worth-reading)

## Why add a fourth crate?

Hold the shortcut for Next Tab. The [window](../Rust/crates/lil-app/src/view.rs) checks whether the current tab is halfway into view before it accepts a repeat. The [headless test](experiments/behavior.md#replay-helper) makes the same decision in a separate piece of code. If we change one, the tests can pass while the window does something else.

We’ve already seen how much the timing matters. With the same held key, [one ordering of events](engine-plan.md#testing-the-timing) selected tab 4 at 60 Hz and tab 3 at 120 Hz.

Here’s the proposed path for a workspace operation. Each arrow means “depends on”.

```text
lil-app  ────►  lil-session  ────►  lil-layout  ────►  lil-motion
window          input and time     tabs and panes     springs
                     ▲
                headless tests
```

Today [`lil-app`](../Rust/crates/lil-app/Cargo.toml) calls both libraries directly. It also depends on GPUI. During the transition it can still use `lil-motion` for the slow-motion effect and `lil-layout` for drawing types.

We could put key repeats in `lil-layout` and get headless tests that way too. I’d keep them separate because a script can select a tab without caring how fast someone can hold down a key. The session owns a `Workspace` and decides when to issue each operation. Layout decides what the operation does to the panes.

## Where the code goes

I’d move **Next Tab** first. Run the [held-key test](experiments/behavior.md#hold-next-tab) through the new session, connect the shortcut to it, then delete the duplicate repeat check from the test helper. Here’s where the rest of the code would go as we move it.

```text
Rust/crates/
├── lil-app/
│   └── src/
│       ├── main.rs         Open the window and connect it to a session
│       ├── bindings.rs     Map platform shortcuts to actions
│       ├── view.rs         Translate events, draw a frame and request redraws
│       ├── theme.rs        Colors, fonts and spacing
│       ├── demo.rs         Play a scripted sequence of actions
│       └── offscreen.rs    Render pixels without showing the window
├── lil-session/            Proposed library
│   ├── src/
│   │   ├── lib.rs          Session, dispatch, advance_to, selection and frame
│   │   ├── action.rs       Workspace operations, results and errors
│   │   ├── input.rs        Key repeats, clicks, drag thresholds and capture
│   │   └── timeline.rs     Input timestamps, motion and redraw decisions
│   └── tests/
│       └── behavior.rs     Replay input through the public API
├── lil-layout/
│   └── src/
│       ├── lib.rs          Export the types callers need
│       ├── geometry.rs     Rectangles in points, axes and directions
│       ├── tree.rs         Split weights, pane sizes and removal
│       └── workspace.rs    Tabs, focus, pane operations and frame geometry
└── lil-motion/
    └── src/
        ├── lib.rs          Spring state, retargeting and when to stop
        └── solver.rs       Calculate the next position and velocity
```

The current [`commands.rs`](../Rust/crates/lil-app/src/commands.rs) would split in two. The app knows which key maps to Next Tab. The session knows what Next Tab does and whether a held key can repeat it. Play Demo and Toggle Slow Motion can stay in the app.

**The caller supplies time.** The window reads a clock. A test supplies exact timestamps. For a close at 65 ms, the session advances motion to 65 ms, then closes the pane. Inputs with the same timestamp run in arrival order. Reading a frame twice leaves the state alone.

Spring calculations run on the CPU, initially on the UI thread. When something is moving, the session asks the window for another frame. Once the last change is on screen, the window can wait for input.

**Layout owns the rectangles.** A drag starts when input crosses the threshold. Layout then moves the tab and makes room for it. A frame describes where the tabs and panes are. The window decides how to draw them. We can test focus without a GPU, check clipping [offscreen](../Rust/crates/lil-app/src/offscreen.rs) and measure latency in a real window.

## Selecting a tab

Say you ask an agent to select the Mail tab while you’re rearranging tabs.

1. A click gives us the ID of the tab under the pointer. A [CLI or MCP request](apps.md#checking-the-result) gives the host a workspace ID and a tab ID. The host checks access and finds the session.
2. Both paths call `session.dispatch(at, Action::SelectTab(id))`. The session advances time and checks the ID against the [live tabs](../Rust/crates/lil-layout/src/workspace.rs).
3. If Mail moved from third to first, the ID still selects Mail. If Mail closed, the caller gets `TabGone` even if the last frame still shows it shrinking.
4. On success, the caller gets the active tab and focused pane. It can read the result immediately, while the highlight is still moving.

That’s why the session exposes both `selection()` and `frame()`. One tells an agent where the next command will go. The other tells the renderer what to draw.

We tried the Rust API in a temporary crate. Eight headless tests passed, including the reorder and close case. It used just `lil-layout` and `lil-motion`. The test called the API directly. CLI and MCP integration are still ahead.

## Trying a different spring solver

The [spring](../Rust/crates/lil-motion/src/lib.rs) already has a small public API. Keep `Spring::step` in charge of stopping near the target. Extract the math into a private function with this signature.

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
| Make a long file easier to read | Move related code into a private module. About half of [`workspace.rs`](../Rust/crates/lil-layout/src/workspace.rs) is tests. |
| Keep GPUI out of headless tests | A separate library with its own dependency list. Check it with `cargo tree -p lil-session` once it exists. |
| Let multiple backends implement a service | Define the smallest trait the caller needs once we know how the implementations differ. |
| Speed up building after an edit | [Measure the build](https://doc.rust-lang.org/cargo/reference/timings.html) before splitting. A long chain of crates can leave each waiting for the previous one. |

Start with private helpers. Use [`pub(super)` or `pub(crate)`](https://doc.rust-lang.org/reference/visibility-and-privacy.html) when another module needs access. Keep the public names in `lib.rs`, as [`lil-layout`](../Rust/crates/lil-layout/src/lib.rs) already does. If two crates keep needing each other’s private state, I’d put those modules back together.

## Native windows and editable apps

`lil-session` and `lil-layout` belong to the multiplexer. A reusable UI engine should be able to draw a mail app on its own, with no knowledge of tabs or split panes. I’d wait to create each new crate until we’re building the feature that needs it.

| When | What I’d add |
| --- | --- |
| We draw the first native macOS window | `lil-macos` with `window`, `events`, `display_link`, `metal` and `core_text` modules. Keep native handles and unsafe calls here. Add text input and accessibility as we support them. |
| The multiplexer and an app both need to draw text and controls | `lil-ui` with `controls`, `layout`, `text`, `paint`, `hit_test` and `accessibility` modules. The host converts pane rectangles into space for controls. |
| An agent connects to the host | Start `cli` and `mcp` as modules in `lil-app`. Have both read the same action descriptions. Keep permission checks and workspace lookup together in the host. |
| We bring up Windows or Linux | Add `lil-windows` or `lil-linux`. Each translates native events and draws the same portable commands. The executable chooses a backend. The session stays independent of the OS. |
| An edited app runs in a separate process | Start with the [mail filter](experiments/mail-filter.md). Extract `lil-protocol` when both programs need the same versioned requests, replies and errors. Keep app-specific actions such as `save_filter` in the app. |

The native engine can use Rust’s standard library, our own crates and OS APIs. The [prototype’s GPUI dependencies](../Rust/Cargo.toml) can go once the native path works. Rebuilding one crate and replacing a running app are separate problems. For live editing we also need to preserve state, check the new version and [keep the last working one available](apps.md#editing-an-installed-app).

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
