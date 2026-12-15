# lil.tech UI engine

The prototype is a window manager. Open a tab, split a pane, then close it before it finishes opening. Focus changes immediately and the panes keep moving. We want that behavior to hold when each pane contains a real app.

Our goal is a **native Rust engine with no third-party dependencies**. The prototype already uses [lil-layout](../Rust/crates/lil-layout/src/workspace.rs) for pane geometry and [lil-motion](../Rust/crates/lil-motion/src/lib.rs) for springs. [GPUI](research/gpui.md) still handles windows, input and drawing. On macOS we plan to call [AppKit](research/appkit.md), Core Text and Metal directly.

## Start here

| Page | What it covers |
| --- | --- |
| [Research](research/README.md) | 10 projects, with source links, trade-offs and examples. |

## Try the prototype

On macOS with Xcode and the [pinned Rust toolchain](../Rust/rust-toolchain.toml) installed, run the demo from the repository root.

```sh
cd Rust
cargo run -p lil-app -- --demo
```

The [demo](../Rust/crates/lil-app/src/demo.rs) starts after four seconds. Watch how the panes change direction when the next command arrives. Run `cargo run -p lil-app` from `Rust/` to try the [keyboard shortcuts](../Rust/crates/lil-app/src/commands.rs) yourself.
