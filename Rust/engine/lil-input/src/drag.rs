//! Direct manipulation from timestamped pointer events.

use std::time::Duration;

/// Object state for drawing during a drag and seeding a spring on release.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragSample {
    /// Object position in window points, retaining the initial grab offset.
    pub position: [f32; 2],
    /// Smoothed velocity in points per second, positive to the right and down.
    pub velocity: [f32; 2],
    /// Once the threshold is crossed, returning to the start still counts as a drag.
    pub dragging: bool,
}

#[derive(Debug, Clone, Copy)]
struct Contact {
    origin: [f32; 2],
    start: [f32; 2],
    pointer: [f32; 2],
    at: Duration,
    velocity: [f32; 2],
    dragging: bool,
}

impl Contact {
    fn sample(&self) -> DragSample {
        if !self.dragging {
            return DragSample {
                position: self.origin,
                ..DragSample::default()
            };
        }
        DragSample {
            position: std::array::from_fn(|i| self.origin[i] + (self.pointer[i] - self.start[i])),
            velocity: self.velocity,
            dragging: true,
        }
    }
}

/// Tracks one pointer. The caller owns the dragged object and decides where it can land.
/// Use event timestamps from the same clock throughout a gesture. Read [`Self::sample`]
/// to draw as often as needed between events.
///
/// ```
/// use lil_input::Drag;
/// use std::time::Duration;
///
/// let mut drag = Drag::default();
/// drag.press(Duration::ZERO, [30., 12.], [20., 8.]);
/// let held = drag.update(Duration::from_millis(20), [40., 12.]).unwrap();
/// assert_eq!(held.position, [30., 8.]);
/// let end = drag.release(Duration::from_millis(40), [50., 12.]).unwrap();
/// assert_eq!(end.position, [40., 8.]);
/// assert!(end.dragging && end.velocity[0] > 0.);
/// assert!(!drag.captured());
/// ```
#[derive(Debug, Clone)]
pub struct Drag {
    threshold: f32,
    contact: Option<Contact>,
}

impl Default for Drag {
    fn default() -> Self {
        Self::new(4.)
    }
}

impl Drag {
    /// Start moving when the distance from the press exceeds this many points.
    /// The default is four. Pass zero to follow the first movement.
    pub fn new(threshold: f32) -> Self {
        Self {
            threshold: threshold.max(0.),
            contact: None,
        }
    }

    /// Begin a new gesture at the object's visible position, replacing any previous one.
    /// Non-finite coordinates cancel capture.
    pub fn press(&mut self, at: Duration, pointer: [f32; 2], origin: [f32; 2]) -> bool {
        let valid = pointer.into_iter().chain(origin).all(f32::is_finite);
        self.contact = valid.then_some(Contact {
            origin,
            start: pointer,
            pointer,
            at,
            velocity: [0.; 2],
            dragging: false,
        });
        valid
    }

    /// True from the press until release or cancellation, even before dragging starts.
    pub fn captured(&self) -> bool {
        self.contact.is_some()
    }

    pub fn dragging(&self) -> bool {
        self.contact.as_ref().is_some_and(|c| c.dragging)
    }

    /// The latest position and velocity. Drawing never advances the estimator.
    pub fn sample(&self) -> Option<DragSample> {
        self.contact.as_ref().map(Contact::sample)
    }

    /// Record one motion event. Late or tied timestamps update position in event
    /// order without rewinding time or creating a velocity spike.
    pub fn update(&mut self, at: Duration, pointer: [f32; 2]) -> Option<DragSample> {
        let c = self.contact.as_mut()?;
        if !pointer.into_iter().all(f32::is_finite) {
            self.cancel();
            return None;
        }
        let distance = (pointer[0] - c.start[0]).hypot(pointer[1] - c.start[1]);
        c.dragging |= distance > self.threshold;

        // Exponential smoothing over 60 ms. A stationary release decays an old throw.
        // Measure even before crossing the threshold so sampling rate doesn't change it.
        if at > c.at {
            let dt = (at - c.at).as_secs_f32();
            let weight = -(-dt / 0.060).exp_m1();
            for (i, velocity) in c.velocity.iter_mut().enumerate() {
                let speed = ((pointer[i] - c.pointer[i]) / dt).clamp(-4000., 4000.);
                *velocity += (speed - *velocity) * weight;
            }
            c.at = at;
        }
        c.pointer = pointer;
        let sample = c.sample();
        if !sample.position.into_iter().all(f32::is_finite) {
            self.cancel();
            return None;
        }
        Some(sample)
    }

    /// Include the final position, then end capture. A click returns its original
    /// position and zero velocity. A second release returns `None`.
    pub fn release(&mut self, at: Duration, pointer: [f32; 2]) -> Option<DragSample> {
        let end = self.update(at, pointer);
        self.cancel();
        end
    }

    /// Forget the gesture without producing a release or a throw. Returns whether
    /// a pointer had been captured.
    pub fn cancel(&mut self) -> bool {
        self.contact.take().is_some()
    }
}
