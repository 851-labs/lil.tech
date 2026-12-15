[Engine notes](README.md) / [Build your first app](getting-started.md)

# Apps and agents

In [Notes](../Rust/apps/lil-notes/src/lib.rs), you can click **New note**, press ⌘N or ask an agent to call `new-note`. All three send `Cmd::New` to the same model. The app decides which operations an agent can discover. A password field, for example, shouldn’t automatically become a tool just because it’s on screen.

- [One operation, several interfaces](#one-operation-several-interfaces)
- [Choose a session](#choose-a-session)
- [Working at the same time](#working-at-the-same-time)
- [Open a gallery case](#open-a-gallery-case)
- [Checking the result](#checking-the-result)
- [Editing an installed app](#editing-an-installed-app)
- [What Diri does in Odin](#what-diri-does-in-odin)

## One operation, several interfaces

[`App::ACTIONS`](../Rust/engine/lil-ui/src/app.rs) lists the public names, descriptions and typed actions. [`lil-actions`](../Rust/engine/lil-actions/src/lib.rs) uses the list to answer CLI discovery and generate [MCP tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools). Two entries from Notes illustrate both supported argument shapes.

```rust
Action::new("new-note", "Create an empty note", Cmd::New),
Action::text("replace-note", "Replace the selected note with ID REVISION content", Cmd::Replace),
```

The default `invoke` calls `update` and returns the app’s `status`. For a text argument or a separate read result, override `invoke`. Notes uses this to check the revision before accepting a replacement. A control’s ID is local to the view. The action name stays the same if the control moves, changes its label or disappears from the current view.

## Choose a session

Run `cargo build --offline --locked -p lil-notes` from `Rust/`. Each launch creates a new notebook in memory.

| Run `target/debug/lil-notes` with | What happens |
| --- | --- |
| `--headless` | Read one command per line. `list` shows the catalog. `status` shows the public summary. |
| `--mcp` | Serve the same operations as tools over standard input and output. Use `tools/list` for discovery. |
| `--live-cli` or `--live-mcp` | Open a Mac window and let the parent process control that same window through its pipes. |
| `--inspect` | Print a snapshot of the controls, their bounds, focus and frame counters. |
| No flags | Open the Mac window with no standard-input command loop. |

The [live connection](../Rust/engine/lil-ui/src/window/live.rs) reads requests on a worker thread. It sends one call to the UI thread, wakes the window and waits for the reply. Closing the input pipe leaves the window open. To work on the same state as a person, start the app in a live mode and keep that process running. Launching a second process creates a different notebook.

A CLI line has a [4 KiB limit](../Rust/engine/lil-actions/src/headless.rs). A single space separates an action from its text. Further spaces are part of the value. For multiline text, pass a JSON string in the MCP `text` argument. Each [MCP request](../Rust/engine/lil-actions/src/mcp.rs) fits on one line of up to 64 KiB. After initialization, a client can send this request to a fresh notebook.

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"replace-note","arguments":{"text":"1 0 First line\nSecond line"}}}
```

**Only give these pipes to a trusted client.** The current host has no per-tool permissions. Anyone controlling the process can invoke every registered action, including `read-note`. The [desktop prototype](commands.md#control-the-sample-inbox) has its own socket protocol.

## Working at the same time

Suppose two edits start from note 1 at revision 0. Try them in the same process.

```sh
printf 'status\nreplace-note 1 0 Hello\nreplace-note 1 0 Later\nread-note\n' |
  target/debug/lil-notes --headless
```

```json
{"ok":true,"status":"notes=4 selected=1 revision=0"}
{"ok":true,"status":"notes=4 selected=1 revision=1"}
{"ok":false,"error":"rejected","message":"The note or revision changed. Read the selected note again."}
{"ok":true,"status":"1 1 Hello"}
```

The first write advanced the revision. The second used an old revision, so [Notes](../Rust/apps/lil-notes/src/model.rs) kept “Hello”. Read the current document again and reconcile any changes before retrying. Selecting another note also invalidates a write to the previous selection.

In live mode, `status` is available while an input method has uncommitted text. The bridge rejects app actions until composition ends. A successful external replacement is undoable in the mounted editor. AppKit keeps the selection and undo history while the same document stays mounted. Switching documents replaces the editor contents.

## Open a gallery case

[UI Playground](../Rust/apps/lil-ui-playground/src/main.rs) registers navigation commands for the CLI and MCP. From `Rust/`, open the [context menu examples](https://lil.tech/docs/components/context-menu) at **Nested submenus** and print the visible controls and Rust snippet.

```sh
cargo run --offline --locked -q -p lil-ui-playground -- \
  --action menus --action 'case Nested submenus' --inspect
```

The window applies startup actions in order. Keep the case title and `case` in one argument. Omit `--inspect` to open the Mac window at that case.

For a running `--headless` or `--live-cli` session, send `menus` and `case Nested submenus` on separate lines. Use `next-case` and `previous-case` to step through examples, just like Page Down and Page Up in the window. Send `filter Mixed checkmark` to search across components and `clear-filter` to restore the full sidebar.

The [gallery](../Rust/apps/lil-ui-playground/src/view.rs) keeps **Copy code** local to the window, so it has no public script command.

## Checking the result

[The integration tests](../Rust/tests/actions.py) compare discovery, argument validation and results for every advertised action. They also check that `status` omits the body of a note and that a failed write preserves it. [The window tests](../Rust/tests/native_apps.py) send the same requests to a hidden Mac window. Run `python3 -E check-engine.py --native`.

Inspection includes labels. Files exposes names for the rows you can see. Notes uses a generic “Note 1” label and keeps its preview in the drawing. A rendered frame can include everything the user sees.

## Editing an installed app

Calling an existing operation and changing the source are separate tasks. The [Mail experiment](experiments/mail-filter.md) already rebuilds one trusted Rust file while you type. If the new filter fails to compile, the old one continues running. Mail keeps the draft, cursor and selection.

The proposed store would ship source alongside a versioned app. User edits would need to survive updates, with a way to inspect conflicts and return to a working version. Before running third-party code we need to isolate builds and limit access to files, credentials and other services. The examples here run as ordinary programs on your account.

[Dagda](https://github.com/dagda-framework/dagda/blob/cff31d5c362d35a89eb83bff74ec2bdbb3be0ea8/docs/dev-loop.md#L35-L72) restores focus, caret and scroll by ID on a rebuild. In its [text editing example](https://github.com/dagda-framework/dagda/blob/cff31d5c362d35a89eb83bff74ec2bdbb3be0ea8/examples/composition-conflict/main.odin#L224-L246), an agent can edit a second document while the first has unfinished input. The app asks the agent to retry if it tries to overwrite the text you’re composing.

## What Diri does in Odin

[Diri](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/mcp_diri.odin#L11-L29) has examples of tools for reading a session and splitting a pane.

One reason to compare results across interfaces is that two handlers can interpret the same request differently. In Diri’s source the [MCP tool](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/mcp_diri.odin#L1002-L1006) accepts `bottom`. The [code receiving the request](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L1941-L1962) treats every direction except left as right. The [keyboard path](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L5391-L5397) handles down separately. This comparison comes from reading the source.

Diri’s [first version used Rust and GPUI](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L3-L19). Its Odin version has a [single frame callback](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L4113-L4127). The platform passes it input events and a buffer for drawing commands. The callback releases temporary memory on return and [reports whether it needs another frame](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/platform.h#L243-L257).

Odin’s [custom allocators](https://odin-lang.org/docs/overview/#allocators) and [C interoperability](https://odin-lang.org/docs/overview/#foreign-system) fit that design. The team also had to [fix a leak](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L395-L403) when Apple’s worker threads skipped Odin’s normal cleanup.

On an M4 Max, Diri [reported 70–85 ms](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L42-L58) from process start to handing the first frame to the display. The team changed both the language and the UI framework, so these measurements can’t isolate the effect of the language. For live editing we care about a different interval, from saving the source to seeing the new behavior.
