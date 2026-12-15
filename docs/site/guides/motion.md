# Motion

Keep a `Spring` in your model and change its target whenever an action interrupts the animation.

## Reverse a moving button

The button below travels between the left and right edges of the window. Its spring stores a fraction of the available travel, so resizing the window changes the distance in points while preserving progress.

`update` changes the destination. `animate` advances the spring, and `view` reads its current value. Pressing Space while the button has focus sends it back the other way.

```rust
use lil_ui::motion::{Spring, SpringParams};
use lil_ui::{App, ButtonStyle, Event, Input, Rect, Runtime, Ui};
use std::time::Duration;

struct Slide {
    position: Spring,
    last: Duration,
}

impl App for Slide {
    type Action = ();

    fn update(&mut self, _: ()) -> Result<(), String> {
        self.position.set_target(1. - self.position.target());
        Ok(())
    }

    fn animate(&mut self, at: Duration, reduced: bool) -> bool {
        let dt = at.saturating_sub(self.last).as_secs_f32();
        self.last = at;
        if reduced {
            self.position.finish();
            return false;
        }
        self.position.step(dt, SpringParams::new(0.4, 0.), 0.001)
    }

    fn view(&self, ui: &mut Ui<()>) {
        let lane = ui.bounds().inset(12.);
        let left = Rect::new(lane.x, lane.y, lane.w.min(96.), lane.h);
        let right = left.translated(lane.w - left.w, 0.);
        let button = left.lerp(right, self.position.value());
        ui.button(1, button, "Reverse", (), ButtonStyle::default());
    }
}

fn main() {
    let slide = Slide {
        position: Spring::at(0.),
        last: Duration::ZERO,
    };
    let mut rt = Runtime::new(slide, 320., 64.);
    let reverse = Event::Input(Input::Activate(1));
    rt.input(Duration::ZERO, reverse.clone());
    rt.input(Duration::from_millis(80), reverse);
    let spring = rt.model().position;
    assert_eq!(spring.target(), 0.);
    assert!(spring.value() > 0. && spring.velocity() > 0.);

    rt.set_reduced_motion(true);
    rt.draw(Duration::from_millis(80));
    assert_eq!(rt.bounds(1).unwrap().x, 12.);
    assert!(!rt.needs_frame());
}
```

## What happens at 80 milliseconds?

The second activation arrives as the button moves right. It sets the target to zero, but `set_target` preserves position and velocity. The button can keep moving right briefly while it slows down. Use `finish` to land immediately on the latest target when the user requests reduced motion.

The runtime can call `App::animate` twice at the same timestamp, once before the action and once afterward. Compute elapsed seconds from the supplied times. A fixed increment per call would move the button twice during that one event.

## Tune the spring

The first argument to `SpringParams::new` sets the undamped period in seconds. Settling time also depends on velocity, damping, and precision. Zero bounce gives critical damping. Positive bounce allows overshoot, so leave room beyond the endpoints if you increase it.

Here the precision is one thousandth of the travel, or 0.2 points at this window size. `Spring::step` returns `true` while another frame is needed. The runtime rebuilds the view once more when the spring settles.

The [Playground model](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-playground/src/motion.rs) also carries drag velocity into a spring. For several values on one clock, see [`Animations` in lil-motion](/docs/api/lil-motion).
