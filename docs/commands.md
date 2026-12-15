[Engine notes](README.md) / [Apps and agents](apps.md)

# Controlling a workspace

Start in `Rust/`. This example runs the same workspace code as the window. It uses a 1040 × 680 point viewport and needs no display.

```sh
cargo build --locked --offline -p lil-app
printf '%s\n' 'pane split down' layout 'tab new' 'tab move left' 'tab select 1' |
  target/debug/lil --headless
```

The first split gives focus to pane 2. The two panes have the same width and height, and pane 2 starts eight points below pane 1. When the second tab moves to the left, tab 1 is on the right. `tab select 1` still takes you back to the split.

## Control an open window

The window accepts commands only when you start it with `--listen`. The path chooses the workspace. In this example each invocation of `--socket` talks to the same window.

```sh
dir=$(mktemp -d /tmp/lil.XXXXXXXX)
socket="$dir/workspace.sock"
target/debug/lil --listen "$socket" &
```

Once the window opens, try the following in the same shell.

```sh
target/debug/lil --socket "$socket" pane split down
target/debug/lil --socket "$socket" layout
target/debug/lil --socket "$socket" pane select 1
```

The [listener](../Rust/multiplexer/lil-app/src/ipc/server.rs) uses a Unix socket in a private directory owned by your user. Any process running as you that can reach that socket can control this workspace, including closing a tab. The app refuses to overwrite an existing file. Closing the window removes its socket. Run `rmdir "$dir"` afterward to remove the empty directory.

One worker waits for requests. It sends each complete line to the UI thread and waits for the reply. A read at rest leaves drawing paused. A change such as a split requests a frame. If the caller times out after sending a change, check `status` before retrying it.

## Connect an MCP client

Keep the window above open. An MCP client can launch `lil` as a local subprocess. In the same shell, run `printf '%s\n' "$PWD/target/debug/lil" "$socket"` to print the two absolute paths. Use the first as the executable and pass `--mcp` and the second path as its two arguments. Here’s an example of those settings.

```json
{
  "command": "/path/to/lil.tech/Rust/target/debug/lil",
  "args": ["--mcp", "/tmp/lil.EXAMPLE/workspace.sock"]
}
```

The client calls `tools/list` to discover the workspace commands. For example, to split downward, it calls `pane_split` with `{"direction":"down"}`. Call `layout` with `{}` to check the result. Both the CLI and MCP [use the same operations](../Rust/multiplexer/lil-session/src/catalog.rs). The MCP name replaces the space in a verb with an underscore. Select a tab or pane by passing `{"id":2}` to `tab_select` or `pane_select`.

On macOS the [bridge](../Rust/multiplexer/lil-app/src/mcp.m) uses Foundation to parse JSON. It accepts [MCP over stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio), including [per-request metadata](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning) and the [older initialization handshake](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). It processes one message at a time with a limit of 64 KiB per line. Stopping a client cannot undo a command that already reached the window.

Anyone you let use this connection can run **all workspace commands**, including close. The read-only and destructive hints tell the client what an operation does. They don’t enforce permissions. The bridge exposes no generic shell, file or keyboard input.

## Control the sample inbox

Start the window with `--mail --listen "$socket"` to try the sample inbox. Or [start a trusted filter](experiments/mail-filter.md#try-it-in-a-pane) and add `--listen "$socket"` to that command. The three [Mail operations](../Rust/apps/lil-mail/src/pane.rs) are available on the socket while the pane is open, even on another tab.

| CLI command | MCP tool | Effect |
| --- | --- | --- |
| `mail status` | `mail_status` | Read the active revision, matching IDs, open message ID, build progress, failure and rollback availability. |
| `mail select 1` | `mail_select` with `{"id":1}` | Open a message in the current result without changing the active tab. |
| `mail rollback` | `mail_rollback` | Restore one previous successful result. Leave the file on disk unchanged. |

The MCP client can opt in with `target/debug/lil --mcp "$socket" --mail`. At startup, the bridge asks whether the inbox is available. The usual 16 workspace tools are joined by three Mail tools only if that check succeeds. If the pane closes, calls fail and the next connection omits the Mail tools.

These commands return no draft text, source paths or compiler diagnostics. A socket client cannot choose a file to run. A separate process with permission to write the trusted file can still change the code that runs when you save.

On a logged-in Mac, [run the integration tests](../Rust/check-native.py) from `Rust/`.

```sh
python3 check-native.py
```

The [protocol test](../Rust/multiplexer/lil-app/tests/mcp.py) checks each command against a simulated host. The [window test](../Rust/multiplexer/lil-app/tests/live.py) sends CLI and MCP requests to an invisible window and compares the replies with a fresh headless session. The [inbox test](../Rust/multiplexer/lil-app/tests/mail.py) edits a temporary Rust filter and checks what both clients can see. The [AppKit tests](../Rust/engine/lil-macos/tests/check.sh) run under AddressSanitizer and UndefinedBehaviorSanitizer.

To check the desktop without the sample app, build and test it with the same flag. The protocol test checks all 34 workspace commands and verifies that the binary rejects the Mail options.

```sh
cargo build --locked --offline -p lil-app --no-default-features
python3 multiplexer/lil-app/tests/mcp.py target/debug/lil --no-default-features
```

## Commands

| Command | Meaning |
| --- | --- |
| `status` or `list` | Read the tab IDs in order, the active tab, its panes, focus and zoom. |
| `layout` | Include the rectangles of the panes that will be visible once motion settles. |
| `tab new` / `tab close` | Create a tab or close the active tab. |
| `tab prev` / `tab next` | Cycle through tabs. |
| `tab select 2` | Select the tab whose ID is 2. |
| `tab move left` / `tab move right` | Move the active tab one position. |
| `pane split down` | Split the focused pane. The new pane gets focus. |
| `pane select 2` | Focus pane 2 in the active tab. |
| `pane focus prev` / `pane focus next` | Cycle through panes in layout order. |
| `pane focus left` | Focus a neighbor. |
| `pane swap left` / `pane move left` | Swap with a neighbor or move the pane to the edge. |
| `pane resize right` | Move the divider by one resize step. |
| `pane zoom` / `pane close` | Toggle zoom or close the focused pane. |

The directional pane commands accept `left`, `right`, `up` and `down`. The [command catalog](../Rust/multiplexer/lil-session/src/catalog.rs) defines each operation and its arguments. Run `target/debug/lil --help` to read that list.

## Reading the result

`--headless` creates a fresh session, reads a line, applies it, finishes any motion and prints one JSON object. Keep the process open for as many commands as you need. The session ends at EOF.

After `pane split down`, `layout` returns these values. Coordinates start at the top left of the window and increase to the right and down.

```json
{
  "ok": true,
  "tabs": [1],
  "active_tab": 1,
  "focused_pane": 2,
  "panes": [1, 2],
  "zoomed": false,
  "layout": [
    { "id": 1, "x": 10, "y": 46, "width": 1020, "height": 308 },
    { "id": 2, "x": 10, "y": 362, "width": 1020, "height": 308 }
  ]
}
```

IDs belong to one session. If another edit closed your target, the reply has `ok: false` and the error `tab_gone` or `pane_gone`. Read `status` again before choosing a new target. An accepted operation can leave the layout unchanged, for example when you try to move the leftmost tab further left.
