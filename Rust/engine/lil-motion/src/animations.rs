use std::collections::HashMap;
use std::hash::Hash;
use std::time::Duration;

use crate::{Spring, SpringParams};

/// Scalar springs keyed by stable identifiers, sharing a clock and motion settings.
///
/// Supply event and frame timestamps from the same origin. Each event advances
/// all springs to that instant before changing one. Late events take effect at
/// the latest timestamp. Reading a value never advances time.
///
/// ```
/// use lil_motion::{Animations, SpringParams};
/// use std::time::Duration;
///
/// let mut motion = Animations::new(SpringParams::new(0.3, 0.0), 0.001);
/// let hover = (42, "hover");
/// let press = (42, "press");
/// motion.set_target(Duration::ZERO, hover, 1.0);
/// motion.set_target(Duration::from_millis(25), press, 1.0);
///
/// // Draw this frame even if it is the last one.
/// let again = motion.advance_to(Duration::from_millis(40));
/// assert!(motion.value(&hover) > motion.value(&press));
/// assert!(again);
/// assert!(!motion.advance_to(Duration::from_secs(1)));
/// assert_eq!(motion.value(&press), 1.0);
/// ```
#[derive(Clone, Debug)]
pub struct Animations<K> {
    springs: HashMap<K, Spring>,
    params: SpringParams,
    precision: f32,
    time: Duration,
    reduced_motion: bool,
}

impl<K: Eq + Hash> Animations<K> {
    /// `precision` is the distance from the target at which a slow spring settles.
    ///
    /// # Panics
    /// Panics if the spring parameters or precision are nonfinite, or precision
    /// or the spring frequency is zero or negative.
    pub fn new(params: SpringParams, precision: f32) -> Self {
        assert!(params.omega.is_finite() && params.omega > 0.0 && params.zeta.is_finite());
        assert!(precision.is_finite() && precision > 0.0);
        Self {
            springs: HashMap::new(),
            params,
            precision,
            time: Duration::ZERO,
            reduced_motion: false,
        }
    }

    /// Head toward `target` from the current value and velocity. New keys start at zero.
    ///
    /// # Panics
    /// Panics if `target` is not finite.
    pub fn set_target(&mut self, at: Duration, key: K, target: f32) {
        assert!(target.is_finite());
        let immediate = self.reduced_motion;
        let spring = self.spring_at(at, key);
        spring.set_target(target);
        if immediate {
            spring.finish();
        }
    }

    /// Set a starting value or follow a drag directly. Clears this key's velocity.
    ///
    /// # Panics
    /// Panics if `value` is not finite.
    pub fn jump_to(&mut self, at: Duration, key: K, value: f32) {
        assert!(value.is_finite());
        self.spring_at(at, key).jump(value);
    }

    fn spring_at(&mut self, at: Duration, key: K) -> &mut Spring {
        if at > self.time {
            self.advance_to(at);
        }
        self.springs.entry(key).or_insert(Spring::at(0.0))
    }

    /// Sample every spring. Returns true if another frame is needed after this one.
    pub fn advance_to(&mut self, at: Duration) -> bool {
        if at <= self.time {
            return !self.is_idle();
        }
        let dt = (at - self.time).as_secs_f32();
        self.time = at;
        let mut moving = false;
        self.springs.retain(|_, spring| {
            let active = spring.step(dt, self.params, self.precision);
            moving |= active;
            // A settled zero is indistinguishable from an unused key.
            active || spring.target() != 0.0
        });
        moving
    }

    /// The last sampled value, or zero for a missing key.
    pub fn value(&self, key: &K) -> f32 {
        self.springs.get(key).map_or(0.0, Spring::value)
    }

    /// Forget a key, including any motion still in progress.
    pub fn remove(&mut self, key: &K) {
        self.springs.remove(key);
    }

    /// Enabling reduced motion immediately finishes every spring. New targets
    /// take effect instantly until reduced motion is disabled.
    pub fn set_reduced_motion(&mut self, enabled: bool) {
        if enabled && !self.reduced_motion {
            for spring in self.springs.values_mut() {
                spring.finish();
            }
        }
        self.reduced_motion = enabled;
    }

    /// True if the next change requires input.
    pub fn is_idle(&self) -> bool {
        self.springs.values().all(Spring::is_settled)
    }
}
