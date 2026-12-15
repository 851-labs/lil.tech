//! Record state at input times. Frames and the plot both sample those same springs.

use std::time::Duration;

use lil_ui::motion::{Spring, SpringParams};

const PRECISION: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub ms: i32,
    // Damping ratio in hundredths. A ratio of 1 is critically damped.
    pub damping: i32,
}

impl Tuning {
    pub const QUICK: Self = Self {
        ms: 250,
        damping: 95,
    };
    pub const SMOOTH: Self = Self {
        ms: 500,
        damping: 70,
    };
    pub const BOUNCY: Self = Self {
        ms: 600,
        damping: 40,
    };

    pub fn adjust(self, ms: i32, damping: i32) -> Self {
        Self {
            ms: (self.ms + ms).clamp(150, 1200),
            damping: (self.damping + damping).clamp(30, 130),
        }
    }

    pub fn bounce(self) -> f32 {
        let ratio = self.damping as f32 / 100.;
        if ratio <= 1. {
            1. - ratio
        } else {
            1. / ratio - 1.
        }
    }

    fn params(self) -> SpringParams {
        SpringParams::new(self.ms as f32 / 1000., self.bounce())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub spring: Spring,
    pub tuning: Tuning,
    pub held: bool,
}

#[derive(Clone, Copy, Debug)]
struct Cue {
    at: Duration,
    pose: Pose,
}

#[derive(Debug)]
pub struct Motion {
    pub pose: Pose,
    pub cursor: Duration,
    pub paused: bool,
    pub replaying: bool,
    pub reduce: bool,
    pub system_reduce: bool,
    now: Duration,
    remainder: Duration,
    cues: Vec<Cue>,
}

impl Default for Motion {
    fn default() -> Self {
        let pose = Pose {
            spring: Spring::from_to(0., 100.),
            tuning: Tuning::BOUNCY,
            held: false,
        };
        let mut motion = Self {
            pose,
            cursor: Duration::ZERO,
            paused: false,
            replaying: false,
            reduce: false,
            system_reduce: false,
            now: Duration::ZERO,
            remainder: Duration::ZERO,
            cues: vec![Cue {
                at: Duration::ZERO,
                pose,
            }],
        };
        motion.finish();
        motion
    }
}

impl Motion {
    pub fn reset(&mut self) {
        *self = Self {
            now: self.now,
            reduce: self.reduce,
            system_reduce: self.system_reduce,
            ..Self::default()
        };
    }

    pub fn reduced(&self) -> bool {
        self.system_reduce || self.reduce
    }

    pub fn running(&self) -> bool {
        !self.paused && (self.replaying || (!self.pose.held && !self.pose.spring.is_settled()))
    }

    pub fn advance(&mut self, at: Duration, reduced: bool) -> bool {
        let dt = at.saturating_sub(self.now);
        self.now = self.now.max(at);
        self.system_reduce = reduced;
        if self.reduced() && (self.running() || self.paused) {
            self.finish();
        }
        if self.running() {
            // Keep the fraction of a nanosecond at quarter speed. Otherwise
            // an input right on a frame could slip into the following frame.
            let step = if self.replaying {
                let elapsed = dt.saturating_add(self.remainder);
                self.remainder = elapsed - elapsed / 4 * 4;
                elapsed / 4
            } else {
                dt
            };
            self.cursor = self.cursor.saturating_add(step);
            self.pose = self.sample(self.cursor);
            if self.cursor >= self.last().at && self.pose.spring.is_settled() {
                self.finish();
            }
        } else if self.pose.held && !self.paused {
            // Pointer samples advance the recording even though a stationary
            // pointer needs no animation frames.
            self.cursor = self.cursor.saturating_add(dt);
        }
        self.running()
    }

    fn last(&self) -> Cue {
        *self.cues.last().expect("a recording has an initial pose")
    }

    fn finish(&mut self) {
        self.pose = self.last().pose;
        self.pose.spring.finish();
        self.cursor = self.duration();
        self.paused = false;
        self.replaying = false;
    }

    /// A little extra time on the graph shows the spring at rest.
    pub fn duration(&self) -> Duration {
        let Cue { at, mut pose } = self.last();
        if pose.held {
            return self.cursor.max(Duration::from_millis(100));
        }
        let mut ticks = 1;
        let params = pose.tuning.params();
        while pose.spring.step(0.1, params, PRECISION) {
            ticks += 1;
        }
        at.saturating_add(Duration::from_millis(ticks * 100))
    }

    pub fn sample(&self, at: Duration) -> Pose {
        let index = self.cues.partition_point(|cue| cue.at <= at) - 1;
        let cue = self.cues[index];
        let mut pose = cue.pose;
        if !pose.held {
            let dt = (at - cue.at).as_secs_f32();
            pose.spring.step(dt, pose.tuning.params(), PRECISION);
        } else if let Some(next) = self.cues.get(index + 1) {
            // Interpolate only between pointer samples. On release the
            // measured velocity becomes the spring's initial velocity.
            let t = (at - cue.at).as_secs_f32() / (next.at - cue.at).as_secs_f32();
            let interpolate = |a: f32, b: f32| a + (b - a) * t;
            let from = pose.spring;
            let to = next.pose.spring;
            pose.spring = Spring::from_to(interpolate(from.value(), to.value()), from.target());
            pose.spring
                .set_velocity(interpolate(from.velocity(), to.velocity()));
        }
        pose
    }

    fn record(&mut self, pose: Pose) {
        if self.paused || self.replaying {
            // Branch from the inspected instant and discard only later events.
            self.cues
                .truncate(self.cues.partition_point(|cue| cue.at < self.cursor));
        } else if !self.running() && !self.pose.held {
            self.cues.clear();
            self.cursor = Duration::ZERO;
        }
        self.replaying = false;
        self.paused = false;
        self.pose = pose;
        if self.cues.last().is_some_and(|last| last.at == self.cursor) {
            self.cues.pop();
        }
        // Keep the recent half of a very long uninterrupted gesture.
        if self.cues.len() == 4096 {
            self.cues.drain(..2048);
            let origin = self.cues[0].at;
            for cue in &mut self.cues {
                cue.at -= origin;
            }
            self.cursor -= origin;
        }
        self.cues.push(Cue {
            at: self.cursor,
            pose,
        });
        if self.reduced() && !pose.held {
            self.finish();
        }
    }

    pub fn reverse(&mut self) {
        self.aim(if self.pose.spring.target() < 50. {
            100.
        } else {
            0.
        });
    }

    pub fn aim(&mut self, target: f32) {
        let mut next = self.pose;
        next.spring.set_target(target.clamp(0., 100.));
        next.held = false;
        self.record(next);
    }

    pub fn tune(&mut self, tuning: Tuning) {
        let mut next = self.pose;
        next.tuning = tuning;
        if next.spring.is_settled() {
            next.spring
                .set_target(if next.spring.value() < 50. { 100. } else { 0. });
        }
        next.held = false;
        self.record(next);
    }

    /// The track spans 100 units. Estimate the destination a short time
    /// ahead to let a quick release cross the halfway point.
    pub fn drag(&mut self, x: f32, velocity: f32, held: bool) {
        let target = if held {
            self.pose.spring.target()
        } else if x + velocity * 0.16 < 50. {
            0.
        } else {
            100.
        };
        let mut spring = Spring::from_to(x, target);
        spring.set_velocity(velocity);
        self.record(Pose {
            spring,
            held,
            ..self.pose
        });
    }

    pub fn replay(&mut self) {
        if !self.reduced() {
            self.cursor = Duration::ZERO;
            self.pose = self.sample(self.cursor);
            self.remainder = Duration::ZERO;
            self.replaying = true;
            self.paused = false;
        }
    }

    pub fn scrub(&mut self, fraction: f32) {
        self.seek(self.duration().mul_f64(fraction.clamp(0., 1.).into()));
    }

    pub fn seek(&mut self, at: Duration) {
        if !self.reduced() {
            self.cursor = at;
            self.pose = self.sample(self.cursor);
            self.paused = true;
            self.remainder = Duration::ZERO;
            self.replaying = true;
        }
    }

    pub fn toggle_reduce(&mut self) {
        self.reduce = !self.reduce;
        if self.reduced() {
            self.finish();
        }
    }
}
