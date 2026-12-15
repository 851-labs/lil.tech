# Headless testing

Run Calculator without a window, inspect its keypad at minimum size, and replay a click with a clock you control.

## Repeat a calculation

From `Rust/`, send six commands to one process. Each line produces a JSON reply with the current display in `status`.

```sh
printf '%s\n' digit-1 digit-2 add digit-3 equals equals |
  cargo run --offline --locked --quiet -p lil-calculator -- --headless
```

The first `equals` displays `15`. The second repeats the addition of 3 and displays `18`. Keep related steps in the same process. Each launch starts with a fresh calculator.

## Inspect a pending operation

Suppose the display looks crowded on a small screen. Stop just after pressing **+** and check the space each label gets.

```sh
cargo run --offline --locked --quiet -p lil-calculator -- \
  --size 264 370 --action digit-1 --action digit-2 --action add --inspect
```

The window applies startup options in order at time zero. The first two labels show `12 +` and `12`. Find `16 Button "1"` farther down. Its rectangle uses points measured from the top left. Inspection includes accessible labels, so keep private text out of them.

## Test a canceled click

Use `Runtime::bounds` to locate the [button](/docs/components/button) after layout. The example presses the key, releases outside it, then activates the focused key with Space. Save it as `src/main.rs` in a [project with lil-ui](/docs/first-app) and run `cargo run --offline`. A successful run exits silently.

```rust
use lil_ui::{App, ButtonStyle, Event, Input, Key, KeyPress, Runtime, Ui};
use std::time::Duration;

struct Keypad(u32);

impl App for Keypad {
    type Action = ();

    fn view(&self, ui: &mut Ui<()>) {
        let key = ui.bounds().inset(12.);
        ui.button(16, key, "1", (), ButtonStyle::default());
    }

    fn update(&mut self, _: ()) -> Result<(), String> {
        self.0 += 1;
        Ok(())
    }
}

fn main() {
    let mut rt = Runtime::new(Keypad(0), 80., 80.);
    let down = Duration::ZERO;
    let up = Duration::from_millis(40);
    let key = rt.bounds(16).unwrap();
    let x = key.x + key.w / 2.;
    let y = key.y + key.h / 2.;
    rt.input(down, Event::Input(Input::Press { x, y }));
    assert_eq!(rt.captured(), Some(16));
    rt.input(up, Event::Input(Input::Release { x: 0., y: 0. }));
    assert_eq!(rt.model().0, 0);
    assert_eq!(rt.focused(), Some(16));

    rt.input(up, Event::Key(KeyPress::new(Key::Space)));
    assert_eq!(rt.model().0, 1);
    assert!(rt.is_animating());
    rt.draw(Duration::from_secs(2));
    assert!(!rt.needs_frame());
}
```

## Control elapsed time

Input changes the model immediately. Pass elapsed time from the same starting point to each event and draw. Earlier timestamps reuse the latest time. Here, one draw at two seconds checks that the keypad goes idle without making the test sleep.

Run the [Calculator tests](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-calculator/src/tests.rs) from `Rust/` to compare the full keypad, keyboard, accessibility actions and [script commands](/docs/guides/agents) across three sizes.

```sh
cargo test --offline --locked -p lil-calculator
```
