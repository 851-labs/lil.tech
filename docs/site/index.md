# Quick start

lil is a Rust engine for building native apps. You can run the same app in a macOS window, control it from the command line, or test it without a display.

<!-- spring -->

## Run the spring playground

You'll need a Mac running macOS 14 or later, Xcode, and [rustup](https://rustup.rs/). The repository pins the Rust toolchain and includes all eight engine crates.

```sh
git clone https://github.com/851-labs/lil.tech.git
cd lil.tech/Rust
cargo run --locked --offline -p lil-playground
```

Drag the puck and let go. Click **Reverse** while it’s still moving. The target changes immediately, but the puck keeps its velocity. The [motion guide](/docs/guides/motion) explains how to do that with a spring.

## Explore UI Playground

UI Playground pairs each live control with the Rust code that builds it. Close the spring window and run this command from `Rust/` to open the [context menu gallery](/docs/components/context-menu).

```sh
cargo run --locked --offline -p lil-ui-playground -- --action menus
```

Right-click the target under **Basic actions** and choose **Blue**. Find the matching `MenuItem::new` in the Rust snippet and click **Copy code**. Scroll through the other examples or press ⌘F to search the sidebar by name.

## Try it headless

From the same `Rust/` directory, send a few commands to Calculator. This works on Linux and Windows too, using a shell that supports `printf`.

```sh
printf 'digit-1\ndigit-2\nadd\ndigit-3\nequals\n' | \
  cargo run -q --locked --offline -p lil-calculator -- --headless
```

The last reply shows `15`. Each command uses the same action as its button on the keypad. See [CLI and MCP](/docs/guides/agents) to discover the commands an app supports.

## Choose a starting point

- [Build your first app](/docs/first-app) with a counter you can use from a window or the terminal.
- [Explore the examples](/docs/examples) to see native controls, editable documents and large lists.
- [Browse the engine](/docs/architecture) to find the crate you need. You can use [lil-motion](/docs/api/lil-motion) on its own or start with [lil-ui](/docs/api/lil-ui) for a complete app.

The crates are still in development. For now, use a local path dependency from a checkout of the repository.
