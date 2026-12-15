# Your first app

Build a counter with one button. Click it, press Space with the button focused, or send `add` from a terminal. Each interaction calls the same Rust function.

## Create the project

Start in a fresh directory with the [quick start](/docs) prerequisites installed. If you already have a checkout named `lil.tech`, start in its parent directory and skip the clone.

```sh
git clone https://github.com/851-labs/lil.tech.git
cargo new --offline --edition 2024 --vcs none counter
cp lil.tech/Rust/rust-toolchain.toml counter/
cd counter
cargo add --offline --path ../lil.tech/Rust/engine/lil-ui
```

The two directories sit side by side. Cargo records the path relative to `counter/Cargo.toml`, so edits to the engine take effect on your next build. If you only need [headless mode](/docs/guides/headless), append `--no-default-features` to the `cargo add` command to omit the macOS adapter.

## Write the counter

In the new project, replace `src/main.rs` with this program.

```rust
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column,
};
use lil_ui::{Action, Align, App, ButtonStyle, Color, Ui, Window};

struct Counter(u32);

#[derive(Clone, Copy)]
struct Add;

impl App for Counter {
    type Action = Add;
    const ACTIONS: &'static [Action<Add>] = &[Action::new("add", "Add one", Add)];

    fn update(&mut self, _: Add) -> Result<(), String> {
        self.0 = self.0.checked_add(1).ok_or("Counter is full")?;
        Ok(())
    }

    fn status(&self) -> String {
        self.0.to_string()
    }

    fn view(&self, ui: &mut Ui<Add>) {
        let bounds = ui.bounds();
        ui.fill(bounds, Color::rgb(0xf5f6fa), 0.);
        let [number, button] = column(bounds.inset(20.), 12., [Weight(1.), Fixed(44.)]);
        let ink = Color::rgb(0x242530);
        ui.label(1, number, self.status(), 32., ink, true, Align::Center);
        ui.button(2, button, "Add one", Add, ButtonStyle::default());
    }
}

fn main() -> Result<(), String> {
    Window::new("Counter", 280., 184.)
        .min_size(220., 160.)
        .run(Counter(0))
}
```

`Counter` holds the value. The [button](/docs/components/button) sends `Add` to `update`, which increments the count. After a successful update, the runtime calls `view` again. Give each visible label and control a unique, nonzero ID. Keep the ID stable when the element moves so the runtime can track focus.

## Check the result

From `counter/`, send two commands and read the current count.

```sh
printf 'add\nadd\nstatus\n' | cargo run --offline --quiet -- --headless
```

`ACTIONS` registers the public name `add`. Each successful call returns the value from `status`. The last line should read `{"ok":true,"status":"2"}`.

## Open the window

On [macOS](/docs/guides/macos) with the default features enabled, run the same program with a live terminal.

```sh
cargo run --offline -- --live-cli
```

Each launch starts at zero. Click **Add one** twice, then type `add` and press Return in the terminal. Both the window and the reply should show 3.

Resize the window vertically. The [column](/docs/guides/layout) reserves 44 points for the button and gives the remaining height to the number. Change `Fixed(44.)` to `Fixed(60.)` and run it again to see how the two rectangles change.
