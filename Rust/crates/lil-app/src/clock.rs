//! Map GPUI callbacks to elapsed seconds. A key between two redraws consumes
//! part of that interval. The next redraw consumes only the remainder.

use std::time::{Duration, Instant};

/// Resume after a long stall without skipping the entire animation.
const LONGEST_STEP: Duration = Duration::from_millis(50);

#[derive(Default)]
pub struct Clock {
    last: Option<Instant>,
    fixed_step: Option<f32>,
}

impl Clock {
    pub fn input(&mut self, now: Instant) -> f32 {
        // A replay supplies input at the current simulation time. Only drawing
        // the next frame advances it, regardless of how long rendering takes.
        if self.fixed_step.is_some() {
            return 0.;
        }
        self.elapsed(now)
    }

    pub fn frame(&mut self, now: Instant) -> f32 {
        let elapsed = self.elapsed(now);
        self.fixed_step.unwrap_or(elapsed)
    }

    fn elapsed(&mut self, now: Instant) -> f32 {
        self.last.replace(now).map_or(0., |last| {
            now.duration_since(last).min(LONGEST_STEP).as_secs_f32()
        })
    }

    pub fn pause(&mut self) {
        self.last = None;
    }

    pub fn is_live(&self) -> bool {
        self.fixed_step.is_none()
    }

    #[cfg(any(test, feature = "offscreen"))]
    pub fn replay(step: f32) -> Self {
        Self {
            last: None,
            fixed_step: Some(step),
        }
    }

    #[cfg(any(test, feature = "offscreen"))]
    pub fn is_at_rest(&self) -> bool {
        self.last.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_between_frames_splits_the_elapsed_time() {
        let mut clock = Clock::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(clock.input(start), 0.);
        assert_eq!(clock.frame(at(50)), 0.050);
        assert_eq!(clock.input(at(65)), 0.015);
        assert_eq!(clock.input(at(65)), 0.);
        assert_eq!(clock.frame(at(67)), 0.002);
        assert_eq!(clock.frame(at(500)), 0.050);
        clock.pause();
        assert!(clock.is_at_rest());
        assert_eq!(clock.input(at(5_000)), 0.);
        assert_eq!(clock.input(at(5_010)), 0.010);
    }

    #[test]
    fn replay_consumes_one_step_per_frame_regardless_of_keys() {
        let step = 1. / 60.;
        let mut clock = Clock::replay(step);
        let now = Instant::now();
        assert_eq!(clock.frame(now), step);
        assert_eq!(clock.input(now + Duration::from_secs(1)), 0.);
        assert_eq!(clock.frame(now + Duration::from_secs(2)), step);
    }
}
