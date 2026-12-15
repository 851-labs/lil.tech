# lil engine

This archive contains eight Rust libraries and an example app. It builds offline with Rust 1.98.1 and has no third-party crates. Install the toolchain before going offline. To open a window you’ll also need a Mac with macOS 14 or later, Xcode and a Metal device.

## Run the example

Open a terminal in the extracted `lil-engine` directory. The following commands test the counter, then add one and read the result without opening a window.

```sh
cargo test --locked --offline -p lil-ui --example counter
printf 'add\nstatus\n' | cargo run --locked --offline -q -p lil-ui --example counter -- --headless
```

On a Mac, run `cargo run --locked --offline -p lil-ui --example counter -- --live-cli`. Click the button twice and type `add` in the terminal. Both the window and the terminal should show 3.

## Use it in a project

Keep the extracted directory next to your own project. In your project’s `Cargo.toml`, add the following dependency.

```toml
[dependencies]
lil-ui = { path = "../lil-engine/engine/lil-ui" }
```

Copy `main.rs` and `tests.rs` from `engine/lil-ui/examples/counter/` into your project’s `src/` directory. To skip AppKit and Metal even on a Mac, add `default-features = false` to the dependency.

Run `cargo doc --locked --offline --no-deps -p lil-ui --open` in the extracted directory to read the API. The [tutorial](https://github.com/851-labs/lil.tech/blob/main/docs/getting-started.md) shows how to draw a custom button. The [architecture notes](https://github.com/851-labs/lil.tech/blob/main/docs/architecture.md) explain where input, layout and drawing happen.

The sample apps and desktop live in the full repository. This source snapshot uses local paths. The APIs can still change and the crates are unpublished.
