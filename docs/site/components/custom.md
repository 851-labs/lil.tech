# Custom controls

A custom control lets you draw a button, toggle or choice while the runtime handles pointer input, keyboard focus and accessibility.

## Usage

Pass [`Ui::custom`](/docs/api/lil-ui/Ui#method.custom) a control and a painter. The control defines the role, accessible name and action. The painter draws every visible state, including the focus ring.

```rust
use lil_ui::{Align, Color, Control, Rect, Ui};

pub fn press(ui: &mut Ui<()>, rect: Rect, enabled: bool) {
    let button = Control::button("Press", ()).enabled(enabled);
    ui.custom(70, rect, button, |scene, state| {
        let fill = state.background(Color::rgb(0x314a87));
        let radius = if state.input.pressed { 6. } else { 10. };
        let border = if state.input.focused { 2. } else { 0. };
        let ink = Color::rgb(0xffffff);
        scene.quad(state.rect, fill, radius, border, ink);
        let label = &state.element.label;
        let opacity = if state.element.enabled { 1. } else { 0.44 };
        let text = ink.opacity(opacity);
        scene.text(state.rect, label, 14., text, true, Align::Center);
    });
}
```

Handle the `()` action in `App::update`. The runtime calls the painter each time it draws the visible control, including when the pointer moves between calls to `App::view`. The closure must be `Send + Sync + 'static`. Capture owned values with `move`.

## Try it in UI Playground

From `Rust/` on macOS, open [Custom Controls](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages.rs). Press the first button, drag outside and release. The count stays the same. Drag back inside before releasing to activate it.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action custom
```

## Hover, press and focus

[`state.background`](/docs/api/lil-ui/ControlState#method.background) applies the built-in hover, press and disabled shading. To draw a separate indicator, read the immediate flags from `state.input`. Give a press priority over hover and leave the focus ring visible during either state.

```rust
use lil_ui::ControlState;

pub fn indicator(state: ControlState<'_>) -> &'static str {
    if !state.element.enabled {
        "Disabled"
    } else if state.input.pressed {
        "Pressed"
    } else if state.input.hovered {
        "Hovered"
    } else {
        "Ready"
    }
}
```

## Single choice with deselection

Store the chosen ID as `Option<u32>`. Each row sends `Some(id)` when selected and `None` when selected again. Save the action in `App::update` and pass the same current value to every row on the next view.

```rust
use lil_ui::{Align, Color, Control, Rect, Ui};

pub fn option(ui: &mut Ui<Option<u32>>, rect: Rect, id: u32, current: Option<u32>) {
    let selected = current == Some(id);
    let next = (!selected).then_some(id);
    let item = Control::choice(id.to_string(), selected, next);
    ui.custom(id, rect, item, move |scene, state| {
        let base = Color::rgb(if selected { 0x314a87 } else { 0x202633 });
        let ink = Color::rgb(0xf3f6ff);
        let border = if state.input.focused { 2. } else { 0. };
        scene.quad(state.rect, state.background(base), 22., border, ink);
        let label = &state.element.label;
        scene.text(state.rect, label, 14., ink, selected, Align::Center);
    });
}
```

## Checked and unchecked

Use a toggle for an independent setting. Here the accessible checked state and the weight of the word **Bold** come from the same boolean. The action carries the next value.

```rust
use lil_ui::{Align, Color, Control, Rect, Ui};

pub fn bold(ui: &mut Ui<bool>, rect: Rect, checked: bool) {
    let toggle = Control::toggle("Bold", checked, !checked);
    ui.custom(77, rect, toggle, move |scene, state| {
        let base = Color::rgb(if checked { 0x314a87 } else { 0x202633 });
        let ink = Color::rgb(0xffffff);
        let border = if state.input.focused { 2. } else { 0. };
        scene.quad(state.rect, state.background(base), 10., border, ink);
        scene.text(state.rect, "Bold", 16., ink, checked, Align::Center);
    });
}
```

## Disabled controls

Pass `false` to `press` in the usage example. [`Control::enabled(false)`](/docs/api/lil-ui/Control#method.enabled) keeps the button visible, skips it in the Tab order and blocks clicks on controls beneath it. The painter dims the text separately because `state.background` only shades the fill.

Draw inside `state.rect`. When the control scrolls out of view, only the visible part responds to clicks.

## Keyboard and accessibility

Tab moves between enabled controls in declaration order. Space or Return activates the focused control. Give every control a stable, nonzero ID and a descriptive name even if you draw only an [icon](/docs/components/symbols).

## API reference

| API | Use |
| --- | --- |
| [`Ui::custom`](/docs/api/lil-ui/Ui#method.custom) | Pair a control with a painter. |
| [`Control::button`](/docs/api/lil-ui/Control#method.button) | Run a command. |
| [`Control::choice`](/docs/api/lil-ui/Control#method.choice) | Represent one option in a group. |
| [`Control::toggle`](/docs/api/lil-ui/Control#method.toggle) | Expose a checked state. |
| [`ControlState`](/docs/api/lil-ui/ControlState) | Read geometry, input flags, role and animated shading. |
