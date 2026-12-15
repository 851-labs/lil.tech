# Custom controls

A custom control lets you draw a button, toggle or choice while the runtime handles pointer input, keyboard focus and accessibility.

## Usage

```rust
use lil_ui::{Align, Color, Control, Rect, Ui};

pub fn page(ui: &mut Ui<u32>, rect: Rect, id: u32, title: &str, current: u32) {
    let selected = id == current;
    let item = Control::choice(title, selected, id);
    ui.custom(id, rect, item, move |scene, state| {
        let base = Color::rgb(if selected { 0x314a87 } else { 0x202633 });
        let ink = Color::rgb(0xf3f6ff);
        let border = if state.input.focused { 2. } else { 0. };
        scene.quad(state.rect, state.background(base), 7., border, ink);
        scene.text(
            state.rect.inset(8.),
            &state.element.label,
            14.,
            ink,
            selected,
            Align::Left,
        );
    });
}
```

Call `page` once per sidebar row with a unique, stable, nonzero ID. Each row sends its ID as the action. In `App::update`, store that ID as the current page and return `Ok(())`. The next view marks the matching row as selected.

## Choose a role

Use `Control::button` for a command, `Control::toggle` for an independent setting and `Control::choice` for one option in a group. Give each control a descriptive label even if you draw only an [icon](/docs/components/symbols).

Tab moves focus between enabled controls. Space or Return activates the focused control. Calling `.enabled(false)` keeps the control visible and blocks clicks on controls beneath it.

## Draw each state

The [runtime](/docs/api/lil-ui) calls the painter each time it draws the visible control, including when the pointer moves between calls to `App::view`. The closure must be `Send + Sync + 'static`. Use `move` to capture owned values and read the label from `state.element`.

Use `state.background` for hover, press and disabled shading. Draw a visible focus indicator yourself.

Position content using `state.rect`. The runtime clips the drawing to `state.element.bounds`, so a partially visible row keeps its text aligned. [Settings](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/view/macos/navigation.rs) uses this pattern for its sidebar.
