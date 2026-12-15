//! Tune a spring, catch it in flight, then inspect that same motion at quarter speed.

mod motion;
#[cfg(test)]
mod tests;
mod view;

use std::time::Duration;

use lil_ui::input::{Drag, DragSample};
use lil_ui::{Action, App, Context, Event, Input, Key, KeyPress, Ui, Window};
use motion::{Motion, Tuning};
use view::Layout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Reverse,
    Left,
    Right,
    Replay,
    Seek,
    Pause,
    Reset,
    ReduceMotion,
    Preset(Tuning),
    Duration(i32),
    Damping(i32),
}

#[derive(Default)]
struct Playground {
    motion: Motion,
    drag: Drag,
    scrubbing: bool,
}

impl Playground {
    fn state(&self) -> &'static str {
        if self.drag.captured() {
            "Dragging"
        } else if self.motion.reduced() {
            "Reduced motion"
        } else if self.motion.paused {
            "Paused"
        } else if self.motion.replaying {
            "Replay ¼×"
        } else if self.motion.running() {
            "Moving"
        } else {
            "At rest"
        }
    }

    fn cancel(&mut self) -> bool {
        let scrub = std::mem::take(&mut self.scrubbing);
        if self.drag.cancel() {
            self.motion.pose.spring.set_velocity(0.);
            self.motion.aim(self.motion.pose.spring.target());
            return true;
        }
        scrub
    }

    fn follow(&mut self, layout: Layout, sample: DragSample, held: bool) {
        if sample.dragging {
            let value = layout.position(sample.position[0]);
            let speed = 100. * sample.velocity[0] / layout.span();
            self.motion.drag(value, speed.clamp(-350., 350.), held);
        } else if !held {
            self.motion.aim(self.motion.pose.spring.target());
        }
    }

    fn pointer(&mut self, event: Input, cx: Context) -> bool {
        let layout = Layout::new(cx.bounds);
        if let Input::Move { x, y, .. } | Input::Release { x, y } = event
            && (!x.is_finite() || !y.is_finite())
        {
            return self.cancel();
        }
        let motion = &mut self.motion;
        match event {
            Input::Press { x, y } if layout.lane.contains(x, y) => {
                let position = motion.pose.spring.value();
                let [px, py] = layout.puck(position);
                if (x - px).hypot(y - py) <= 24. {
                    self.drag.press(cx.at, [x, y], [px, py]);
                    motion.drag(position, 0., true);
                } else {
                    motion.aim(layout.position(x));
                }
            }
            Input::Press { x, y } if layout.plot.contains(x, y) && !motion.reduced() => {
                self.scrubbing = true;
                motion.scrub((x - layout.plot.x) / layout.plot.w);
            }
            Input::Move {
                x, pressed: true, ..
            } if self.scrubbing => {
                motion.scrub((x - layout.plot.x) / layout.plot.w);
            }
            Input::Release { x, .. } if self.scrubbing => {
                motion.scrub((x - layout.plot.x) / layout.plot.w);
                self.scrubbing = false;
            }
            Input::Move {
                x,
                y,
                pressed: true,
            } if self.drag.captured() => {
                if let Some(sample) = self.drag.update(cx.at, [x, y]) {
                    self.follow(layout, sample, true);
                }
            }
            Input::Release { x, y } if self.drag.captured() => {
                if let Some(sample) = self.drag.release(cx.at, [x, y]) {
                    self.follow(layout, sample, false);
                }
            }
            Input::Cancel | Input::Move { pressed: false, .. } => return self.cancel(),
            _ => return false,
        }
        true
    }
}

impl App for Playground {
    type Action = Command;

    const ACTIONS: &'static [Action<Command>] = &[
        Action::new(
            "reverse",
            "Reverse direction and keep velocity",
            Command::Reverse,
        ),
        Action::new("left", "Send the puck to zero", Command::Left),
        Action::new("right", "Send the puck to 100 percent", Command::Right),
        Action::new(
            "replay",
            "Replay the last motion at quarter speed",
            Command::Replay,
        ),
        Action::text(
            "seek",
            "Pause at an elapsed time in milliseconds",
            Command::Seek,
        ),
        Action::new("pause", "Pause or resume the motion", Command::Pause),
        Action::new("reset", "Restore the initial example", Command::Reset),
        Action::new(
            "reduce-motion",
            "Toggle reduced motion",
            Command::ReduceMotion,
        ),
        Action::new(
            "quick",
            "Use the quick preset",
            Command::Preset(Tuning::QUICK),
        ),
        Action::new(
            "smooth",
            "Use the smooth preset",
            Command::Preset(Tuning::SMOOTH),
        ),
        Action::new(
            "bouncy",
            "Use the bouncy preset",
            Command::Preset(Tuning::BOUNCY),
        ),
        Action::new(
            "shorter",
            "Shorten duration by 50 ms",
            Command::Duration(-50),
        ),
        Action::new(
            "longer",
            "Lengthen duration by 50 ms",
            Command::Duration(50),
        ),
        Action::new(
            "less-damping",
            "Lower damping by 0.05",
            Command::Damping(-5),
        ),
        Action::new("more-damping", "Raise damping by 0.05", Command::Damping(5)),
    ];

    fn invoke(&mut self, action: Command, text: Option<&str>) -> Result<String, String> {
        if let (Command::Seek, Some(value)) = (action, text) {
            if self.motion.reduced() || self.drag.captured() {
                return Err("Seeking is unavailable during a drag or with reduced motion.".into());
            }
            let at =
                Duration::from_millis(value.parse().map_err(|_| "Expected whole milliseconds.")?);
            let end = self.motion.duration();
            if at > end {
                return Err(format!("Enter a time from 0 to {} ms.", end.as_millis()));
            }
            self.motion.seek(at);
        } else if text.is_none() {
            self.update(action)?;
        } else {
            return Err("This action takes no argument.".into());
        }
        Ok(self.status())
    }

    fn update(&mut self, action: Command) -> Result<(), String> {
        if action == Command::Seek {
            return Err("Expected whole milliseconds.".into());
        }
        self.cancel();
        let motion = &mut self.motion;
        let tuning = motion.pose.tuning;
        match action {
            Command::Reverse => motion.reverse(),
            Command::Left => motion.aim(0.),
            Command::Right => motion.aim(100.),
            Command::Replay => motion.replay(),
            Command::Pause if motion.running() || motion.paused => motion.paused = !motion.paused,
            Command::Pause | Command::Seek => {}
            Command::Reset => motion.reset(),
            Command::ReduceMotion => motion.toggle_reduce(),
            Command::Preset(tuning) => motion.tune(tuning),
            Command::Duration(ms) => motion.tune(tuning.adjust(ms, 0)),
            Command::Damping(delta) => motion.tune(tuning.adjust(0, delta)),
        }
        Ok(())
    }

    fn event(&mut self, event: &Event, cx: Context) -> bool {
        match event {
            Event::Input(input) => self.pointer(*input, cx),
            Event::Resize { .. } => self.cancel(),
            Event::Key(key) if key.key == Key::Escape => self.cancel(),
            _ => false,
        }
    }

    fn animate(&mut self, at: Duration, reduced_motion: bool) -> bool {
        self.motion.advance(at, reduced_motion)
    }

    fn shortcut(&self, key: KeyPress) -> Option<Command> {
        if key.command || key.control || key.alt || key.repeated {
            return None;
        }
        match key.key {
            Key::Left => Some(Command::Left),
            Key::Right => Some(Command::Right),
            Key::Char('r') => Some(Command::Reverse),
            Key::Char('p') => Some(Command::Replay),
            Key::Char('k') => Some(Command::Pause),
            _ => None,
        }
    }

    fn status(&self) -> String {
        let pose = self.motion.pose;
        format!(
            "{}  position={:.2}%  velocity={:.2}%/s  target={:.2}%  duration={}ms  damping={:.2}  time={}ms",
            self.state(),
            pose.spring.value(),
            pose.spring.velocity(),
            pose.spring.target(),
            pose.tuning.ms,
            pose.tuning.damping as f32 / 100.,
            self.motion.cursor.as_millis(),
        )
    }

    fn view(&self, ui: &mut Ui<Command>) {
        view::draw(self, ui);
    }
}

fn main() -> Result<(), String> {
    Window::new("Spring playground", 880., 620.)
        .system_style()
        .min_size(650., 560.)
        .run(Playground::default())
}
