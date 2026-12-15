# CLI and MCP

Give a Rust action a public name so a shell script or a Model Context Protocol (MCP) client can call the same code as a control.

## Register a command

In a [project with lil-ui](/docs/first-app), put this in `src/main.rs`. The [switch](/docs/components/switch) uses ID `1` for layout and focus. Scripts use `pin-note` even if the label changes.

```rust
use lil_ui::{Action, App, Ui, Window};

struct Draft {
    pinned: bool,
}

#[derive(Clone, Copy)]
struct TogglePin;

impl App for Draft {
    type Action = TogglePin;
    const ACTIONS: &'static [Action<TogglePin>] =
        &[Action::new("pin-note", "Pin or unpin the draft", TogglePin)];

    fn view(&self, ui: &mut Ui<TogglePin>) {
        if let Some(style) = ui.system_style() {
            ui.fill(ui.bounds(), style.window, 0.);
        }
        let row = ui.bounds().inset(16.);
        ui.system_switch(1, row, "Pinned", self.pinned, TogglePin);
    }

    fn update(&mut self, _: TogglePin) -> Result<(), String> {
        self.pinned = !self.pinned;
        Ok(())
    }

    fn status(&self) -> String {
        format!("pinned={}", self.pinned)
    }
}

fn main() -> Result<(), String> {
    Window::new("Draft", 240., 64.)
        .system_style()
        .run(Draft { pinned: false })
}
```

The default `App::invoke` calls `update` and returns `status`. In your project, try `printf 'pin-note\n' | cargo run --quiet -- --headless` to get `pinned=true`.

## Handle an edit conflict

[Notes](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/lib.rs) adds `Action::text` for replacements. Override `invoke` to validate the string before changing the model. A CLI line can hold 4 KiB. The first space separates the name from its argument, preserving any further spaces.

From `Rust/`, create a note and send two edits based on the same revision.

```sh
printf '%s\n' list new-note read-note \
  'replace-note 5 0 Pack film' 'replace-note 5 0 Pack maps' read-note |
  cargo run --offline --locked --quiet -p lil-notes -- --headless
```

`list` shows the catalog. The first read finds note 5 at revision 0 with an empty body. The second write fails with `rejected`. The final read returns `5 1 Pack film`. Check each reply’s `ok` field. If the selection or revision changed, reread and reconcile the text before retrying.

## Send multiline text over MCP

From `Rust/`, start a fresh notebook. The quoted delimiter preserves `\n` inside one JSON request. Each line can hold 64 KiB.

```sh
cargo run --offline --locked --quiet -p lil-notes -- --mcp <<'MCP'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"replace-note","arguments":{"text":"1 0 Pack film\nPack maps"}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"read-note","arguments":{}}}
MCP
```

`tools/list` includes the registered actions and `status`. The last call returns both lines of note 1 at revision 1.

## Share a session

Use `--live-cli` or `--live-mcp` to share a [Mac window](/docs/guides/macos) with a client. Each launch owns a separate notebook in memory. Only connect trusted clients. They can call every [registered action](/docs/api/lil-actions), including `read-note`. Keep private text out of status summaries and errors.
