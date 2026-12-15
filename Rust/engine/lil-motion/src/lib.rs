//! Springs that can change direction while they move.
//!
//! Suppose you close a sidebar 65 ms after opening it. [`Spring::set_target`]
//! changes where it will end up. Its width and velocity stay the same at that
//! instant, so it can keep opening briefly while it slows down.
//!
//! ```
//! use lil_motion::{Spring, SpringParams};
//!
//! let mut width = Spring::from_to(0.0, 240.0);
//! let params = SpringParams::new(0.5, 0.0);
//! width.step(0.065, params, 0.01);
//! let before = (width.value(), width.velocity());
//! assert!(before.1 > 0.0);
//!
//! width.set_target(0.0);
//! assert_eq!((width.value(), width.velocity()), before);
//! ```
//!
//! [`Spring::step`] evaluates the damped spring equation for the elapsed
//! time in seconds. It returns whether to request another frame. You can
//! pass a long interval in one call after a missed frame.
//!
//! Use [`Animations`] to drive several springs from event and frame timestamps.

mod animations;

pub use animations::Animations;

/// The frequency and damping used by [`Spring::step`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringParams {
    /// Undamped angular frequency, in radians per second.
    omega: f32,
    /// Damping ratio. One gives critical damping and smaller values allow oscillation.
    zeta: f32,
}

impl SpringParams {
    /// Sets the spring's undamped period to `duration` seconds, with a minimum of 1 ms.
    /// Settling time also depends on damping, initial motion and precision.
    ///
    /// `bounce` is clamped to `-0.9..=0.95`. Zero gives critical damping.
    /// From rest, positive values allow overshoot and negative values give
    /// a slower approach to the target.
    pub fn new(duration: f32, bounce: f32) -> Self {
        let bounce = bounce.clamp(-0.9, 0.95);
        Self {
            omega: std::f32::consts::TAU / duration.max(1e-3),
            zeta: if bounce >= 0.0 {
                1.0 - bounce
            } else {
                1.0 / (1.0 + bounce)
            },
        }
    }
}

/// A scalar moving toward a target. Choose one unit for both values, such as
/// window points or a fraction of a control's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
}

impl Spring {
    /// A spring at rest at `value`.
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
        }
    }

    /// Starts at `value` with zero velocity and heads toward `target` on the next step.
    pub const fn from_to(value: f32, target: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target,
        }
    }

    /// The current value, which can overshoot the target.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// The signed rate of change in value units per second.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    /// The value the spring will settle on.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Changes the destination while preserving the current value and velocity.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Sets both the current value and target to `value` and clears velocity.
    pub fn jump(&mut self, value: f32) {
        *self = Self::at(value);
    }

    /// Lands on the current target immediately, with no velocity.
    pub fn finish(&mut self) {
        self.jump(self.target);
    }

    /// Stops at the current value and makes it the new target.
    pub fn halt(&mut self) {
        *self = Self::at(self.value);
    }

    /// Moves the value by `delta` and keeps the velocity and the target.
    ///
    /// If layout moves an item by 20 points, shifting its animated offset by
    /// `-20.0` keeps the item in place until the spring closes the gap.
    pub fn shift(&mut self, delta: f32) {
        self.value += delta;
    }

    /// Sets the signed velocity in value units per second while preserving
    /// position and target. Use a drag's release velocity to carry its motion forward.
    pub fn set_velocity(&mut self, velocity: f32) {
        self.velocity = velocity;
    }

    /// Returns a copy with value, target and velocity multiplied by `factor`.
    pub fn scaled(&self, factor: f32) -> Self {
        Self {
            value: self.value * factor,
            velocity: self.velocity * factor,
            target: self.target * factor,
        }
    }

    /// Returns true when the value equals the target and velocity is exactly zero.
    pub fn is_settled(&self) -> bool {
        self.value == self.target && self.velocity == 0.0
    }

    /// Advances by `dt` seconds and returns whether to request another frame.
    /// A nonpositive interval still checks whether the spring can settle.
    ///
    /// Supply `precision` in the same units as the value. The spring lands exactly
    /// on its target when the remaining distance is below `precision` and its
    /// speed is below `precision` times the undamped angular frequency.
    /// A precision of zero disables this final adjustment.
    pub fn step(&mut self, dt: f32, params: SpringParams, precision: f32) -> bool {
        if self.is_settled() {
            return false;
        }
        if dt > 0.0 {
            let SpringParams { omega, zeta } = params;
            let x0 = self.value - self.target;
            let v0 = self.velocity;
            let (x, v) = if (zeta - 1.0).abs() < 1e-4 {
                // Critically damped: x(t) = (x0 + c·t)·e^(-ωt)
                let c = v0 + omega * x0;
                let decay = (-omega * dt).exp();
                ((x0 + c * dt) * decay, (v0 - omega * c * dt) * decay)
            } else if zeta < 1.0 {
                // Underdamped: x(t) = e^(-ζωt)·(a·cos(ωd·t) + b·sin(ωd·t))
                let omega_d = omega * (1.0 - zeta * zeta).sqrt();
                let a = x0;
                let b = (v0 + zeta * omega * x0) / omega_d;
                let decay = (-zeta * omega * dt).exp();
                let (sin, cos) = (omega_d * dt).sin_cos();
                (
                    decay * (a * cos + b * sin),
                    decay
                        * ((b * omega_d - zeta * omega * a) * cos
                            - (a * omega_d + zeta * omega * b) * sin),
                )
            } else {
                // Overdamped: x(t) = c1·e^(r1·t) + c2·e^(r2·t)
                let s = omega * (zeta * zeta - 1.0).sqrt();
                let r1 = -zeta * omega + s;
                let r2 = -zeta * omega - s;
                let c2 = (v0 - r1 * x0) / (r2 - r1);
                let c1 = x0 - c2;
                let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
                (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
            };
            self.value = self.target + x;
            self.velocity = v;
        }
        // "Barely moving" is relative to the spring's own speed: ω converts a distance into the
        // velocity a spring that far from rest would have.
        if (self.value - self.target).abs() < precision
            && self.velocity.abs() < precision * params.omega
        {
            self.finish();
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [(f32, f32); 3] = [(0.35, 0.0), (0.4, 0.3), (0.5, -0.4)];

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn one_step_equals_many() {
        for (duration, bounce) in KINDS {
            let params = SpringParams::new(duration, bounce);
            let mut whole = Spring::from_to(0.0, 100.0);
            let mut parts = whole;
            whole.step(0.2, params, 0.0);
            for _ in 0..200 {
                parts.step(0.001, params, 0.0);
            }
            assert!(close(whole.value(), parts.value()), "{whole:?} {parts:?}");
            assert!(
                close(whole.velocity() / 100.0, parts.velocity() / 100.0),
                "{whole:?} {parts:?}"
            );
        }
    }

    #[test]
    fn a_new_target_keeps_value_and_velocity() {
        let params = SpringParams::new(0.35, 0.0);
        let mut spring = Spring::from_to(0.0, 100.0);
        spring.step(0.1, params, 0.0);
        let before = spring;
        assert!(before.velocity() > 0.0);
        spring.set_target(-50.0);
        assert_eq!(spring.value(), before.value());
        assert_eq!(spring.velocity(), before.velocity());
        // It keeps going the way it was going before it turns round.
        spring.step(0.01, params, 0.0);
        assert!(spring.value() > before.value());
    }

    #[test]
    fn settles_exactly_on_target() {
        for (duration, bounce) in KINDS {
            let params = SpringParams::new(duration, bounce);
            let mut spring = Spring::from_to(0.0, 1.0);
            let mut frames = 0;
            while spring.step(1.0 / 120.0, params, 1e-4) {
                frames += 1;
                assert!(frames < 2000, "never settled: {spring:?}");
            }
            assert!(spring.is_settled());
            assert_eq!(spring.value(), 1.0);
        }
    }

    #[test]
    fn finishing_lands_on_the_latest_target_and_clears_velocity() {
        let mut spring = Spring::from_to(0.0, 100.0);
        spring.set_velocity(800.0);
        spring.set_target(-10.0);
        spring.finish();
        assert_eq!(spring, Spring::at(-10.0));
    }

    #[test]
    fn no_bounce_means_no_overshoot() {
        let params = SpringParams::new(0.35, 0.0);
        let mut spring = Spring::from_to(0.0, 1.0);
        while spring.step(1.0 / 120.0, params, 1e-4) {
            assert!(spring.value() <= 1.0);
        }
        let bouncy = SpringParams::new(0.35, 0.4);
        let mut spring = Spring::from_to(0.0, 1.0);
        let mut peak: f32 = 0.0;
        while spring.step(1.0 / 120.0, bouncy, 1e-4) {
            peak = peak.max(spring.value());
        }
        assert!(peak > 1.0);
    }

    #[test]
    fn shift_moves_the_value_only() {
        let params = SpringParams::new(0.35, 0.0);
        let mut spring = Spring::from_to(10.0, 0.0);
        spring.step(0.05, params, 0.0);
        let before = spring;
        spring.shift(25.0);
        assert_eq!(spring.value(), before.value() + 25.0);
        assert_eq!(spring.velocity(), before.velocity());
        assert_eq!(spring.target(), 0.0);
    }
}
