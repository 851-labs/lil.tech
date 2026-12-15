# Drawing

Draw from back to front in `App::view`, starting with the background and finishing with the details that should stay visible.

## Reveal part of a progress bar

At 35% complete, a 200-point bar should show 70 points of color. Drawing a shorter rounded rectangle would round the advancing edge too. Instead, draw a second copy of the full track through a narrow clip. This keeps the leading edge straight until it reaches the far corner.

```rust
use lil_ui::{Align, App, Color, Rect, Runtime, Ui, scene::Command};
use std::time::Duration;

struct Progress(u8);

impl App for Progress {
    type Action = u8;

    fn update(&mut self, percent: u8) -> Result<(), String> {
        self.0 = percent.min(100);
        Ok(())
    }

    fn view(&self, ui: &mut Ui<u8>) {
        let bar = ui.bounds().inset(12.);
        let width = bar.w * f32::from(self.0) / 100.;
        ui.fill(bar, Color::rgb(0x273449), 12.);
        ui.with_clip(Rect { w: width, ..bar }, |ui| {
            ui.fill(bar, Color::rgb(0x09685a), 12.);
        });
        let label = format!("Upload {}%", self.0);
        let ink = Color::rgb(0xffffff);
        ui.label(1, bar, label, 13., ink, true, Align::Center);
    }
}

fn main() {
    let mut rt = Runtime::new(Progress(35), 224., 48.);
    let frame = rt.draw(Duration::ZERO);
    let Command::Quad(fill) = &frame.commands()[1] else {
        panic!("expected the progress fill");
    };
    assert_eq!(fill.bounds.w, 200.);
    assert_eq!(fill.clip.w, 70.);
    assert_eq!(rt.elements()[0].label, "Upload 35%");
}
```

## Inspect the frame

`Runtime::draw` returns a `Scene`. At 35%, `Scene::commands` contains two rectangles and one line of text. Each command carries both its original bounds and the visible region. At 0%, the clip has no area, so the closure never runs and the text becomes the second command.

Clips intersect as you nest them. Coordinates stay relative to the window, and the previous clip returns when the closure ends. The label therefore stays centered across the whole bar. For controls inside a clip, only the visible area accepts clicks.

For an outline around the whole bar, call `ui.quad` after the clip with `Color::TRANSPARENT` as the fill. The border extends inward, so it fits the same rectangle.

## Separate labels from decoration

The two fills are decorative. `Ui::label` gives the percentage a stable ID and makes the value available to screen readers and `Runtime::elements`. Use `Ui::ellipsized_label` for a long filename so the host can shorten the displayed text while preserving the full name for inspection.

Use `Ui::text` for details such as the numbers beside the tick marks on the [Playground graph](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-playground/src/view.rs). For an interactive surface, a [custom control](/docs/components/custom) gives your painter access to focus, hover, and press state.
