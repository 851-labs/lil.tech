//! Button interaction and [`Drag`] tracking in window points. Keep one [`Buttons`] per focus group,
//! update its targets whenever layout changes, then deliver events in order.
//!
//! ```
//! use lil_input::{Buttons, Event, Rect, Target};
//!
//! let mut buttons = Buttons::default();
//! let viewport = Rect::new(0., 0., 320., 200.);
//! let save = Target::new(7, Rect::new(12., 8., 80., 28.));
//! buttons.reconcile(&[save], viewport);
//!
//! buttons.input(Event::Press { x: 20., y: 10. });
//! assert!(buttons.state(7).pressed);
//! let reply = buttons.input(Event::Release { x: 20., y: 10. });
//! assert_eq!(reply.activated, Some(7));
//! ```

#![forbid(unsafe_code)]

use std::collections::HashMap;

mod drag;

pub use drag::{Drag, DragSample};
pub use lil_geometry::Rect;

/// A button in paint order. Keep its nonzero ID stable across frames and reordering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Unique, nonzero ID within the focus group.
    pub id: u32,
    /// Hit area in window points. The top and left edges belong to the button.
    pub bounds: Rect,
    /// Disables focus and activation while blocking hits on buttons underneath.
    pub disabled: bool,
}

impl Target {
    /// Create an enabled button.
    pub const fn new(id: u32, bounds: Rect) -> Self {
        Self {
            id,
            bounds,
            disabled: false,
        }
    }
}

/// Semantic events. The host decides which native keys and modifiers map to these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Focus and capture the button under the pointer. A miss clears both.
    Press {
        /// Horizontal position in window points, increasing to the right.
        x: f32,
        /// Vertical position in window points, increasing downward.
        y: f32,
    },
    /// Update hover as the pointer moves, including during capture.
    Move {
        /// Horizontal position in window points, increasing to the right.
        x: f32,
        /// Vertical position in window points, increasing downward.
        y: f32,
        /// Whether the primary button is down. Passing `false` cancels a pending click.
        pressed: bool,
    },
    /// End capture and activate only if the pointer hits the captured button.
    Release {
        /// Horizontal position in window points, increasing to the right.
        x: f32,
        /// Vertical position in window points, increasing downward.
        y: f32,
    },
    /// Clear pointer state on capture loss. Keyboard focus survives.
    Cancel,
    /// Move focus among enabled buttons, wrapping at either end. Cancel any pending click.
    Tab {
        /// Set for Shift-Tab to traverse in reverse paint order.
        reverse: bool,
    },
    /// Activate the focused button on the first Return key press.
    Return {
        /// Set to `true` on automatic repeats to suppress another activation.
        repeated: bool,
    },
    /// Activate the focused button on the first Space key press.
    Space {
        /// Set to `true` on automatic repeats to suppress another activation.
        repeated: bool,
    },
    /// Focus and activate an enabled button by ID, for example from accessibility input.
    Activate(u32),
}

/// One event's result. Activation is delivered once, never stored in widget state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Response {
    /// ID of the button to invoke for this event, if any.
    pub activated: Option<u32>,
    /// Whether the group consumed the event. Even a miss can require a redraw.
    pub handled: bool,
    /// An interaction style changed or the app received an activation.
    pub redraw: bool,
}

/// Interaction styles for one button. A captured button looks pressed only
/// while the pointer is over its current visible bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// This button wins the hit test at the last pointer position.
    pub hovered: bool,
    /// This button has pointer capture and wins the current hit test.
    pub pressed: bool,
    /// Return and Space target this button.
    pub focused: bool,
}

/// Retains focus and pointer capture by ID across layout changes.
#[derive(Debug, Default)]
pub struct Buttons {
    targets: Vec<Target>,
    unique: HashMap<u32, bool>,
    pointer: Option<(f32, f32)>,
    hovered: Option<u32>,
    capture: Option<u32>,
    focused: Option<u32>,
}

impl Buttons {
    /// Supply the full list in paint order. Keyboard navigation follows that order.
    /// The last button at a point wins, including a disabled button blocking one below.
    ///
    /// Reject zero and every occurrence of a duplicate ID. Clip to the viewport,
    /// discard invisible targets, and drop focus and capture for unavailable buttons.
    /// Returns whether any interaction style changed. Never activates a button.
    pub fn reconcile(&mut self, targets: &[Target], clip: Rect) -> bool {
        let before = self.styles();
        self.unique.clear();
        for target in targets {
            self.unique
                .entry(target.id)
                .and_modify(|unique| *unique = false)
                .or_insert(target.id != 0);
        }
        self.targets.clear();
        self.targets.extend(
            targets
                .iter()
                .filter(|t| self.unique[&t.id])
                .filter_map(|t| {
                    let bounds = t.bounds.intersection(clip)?;
                    Some(Target { bounds, ..*t })
                }),
        );
        self.focused = self.focused.filter(|&id| self.enabled(id));
        self.capture = self.capture.filter(|&id| self.enabled(id));
        self.hovered = self.hit();
        self.styles() != before
    }

    /// Visible targets with clipped bounds, including disabled buttons.
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    /// ID of the button with keyboard focus, or `None` when the group has no focus.
    pub fn focused(&self) -> Option<u32> {
        self.focused
    }

    /// Focus an enabled button without activating it. Success returns `true` and
    /// cancels any pending click, even if this button already has focus.
    /// An unavailable ID returns `false` and leaves focus and capture unchanged.
    pub fn focus(&mut self, id: u32) -> bool {
        if !self.enabled(id) {
            return false;
        }
        self.focused = Some(id);
        self.capture = None;
        true
    }

    /// Capture persists while dragging outside, until release or cancellation.
    pub fn captured(&self) -> Option<u32> {
        self.capture
    }

    /// Current drawing state for `id`. Unknown and disabled IDs have all flags clear.
    pub fn state(&self, id: u32) -> State {
        let [hovered, pressed, focused] = self.styles();
        State {
            hovered: hovered == Some(id),
            pressed: pressed == Some(id),
            focused: focused == Some(id),
        }
    }

    fn styles(&self) -> [Option<u32>; 3] {
        let pressed = self.capture.filter(|&id| self.hovered == Some(id));
        [self.hovered, pressed, self.focused]
    }

    fn enabled(&self, id: u32) -> bool {
        self.targets.iter().any(|t| t.id == id && !t.disabled)
    }

    fn hit(&self) -> Option<u32> {
        let (x, y) = self.pointer?;
        self.targets
            .iter()
            .rev()
            .find(|t| t.bounds.contains(x, y))
            .filter(|t| !t.disabled)
            .map(|t| t.id)
    }

    fn point(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        self.hovered = self.hit();
    }

    /// Follow the current focus in either direction, wrapping to the first enabled ID.
    fn next(&self, mut ids: impl Iterator<Item = u32> + Clone) -> Option<u32> {
        let first = ids.clone().next();
        ids.find(|&id| Some(id) == self.focused);
        ids.next().or(first)
    }

    /// Process one event. Keyboard or accessibility activation supersedes a pending click.
    pub fn input(&mut self, event: Event) -> Response {
        let before = self.styles();
        let mut activated = None;
        let handled = match event {
            Event::Press { x, y } => {
                self.point(x, y);
                self.capture = self.hovered;
                self.focused = self.hovered;
                self.capture.is_some()
            }
            Event::Move { x, y, pressed } => {
                self.point(x, y);
                let captured = self.capture.is_some();
                if !pressed {
                    self.capture = None;
                }
                captured || self.hovered.is_some()
            }
            Event::Release { x, y } => {
                self.point(x, y);
                let captured = self.capture.take();
                activated = captured.filter(|&id| self.hovered == Some(id));
                captured.is_some()
            }
            Event::Cancel => {
                self.pointer = None;
                self.hovered = None;
                self.capture.take().is_some()
            }
            Event::Tab { reverse } => {
                let ids = self.targets.iter().filter(|t| !t.disabled).map(|t| t.id);
                self.focused = if reverse {
                    self.next(ids.rev())
                } else {
                    self.next(ids)
                };
                self.capture = None;
                self.focused.is_some()
            }
            Event::Return { repeated } | Event::Space { repeated } => {
                if !repeated {
                    activated = self.focused;
                }
                self.focused.is_some()
            }
            Event::Activate(id) => {
                activated = self.enabled(id).then_some(id);
                activated.is_some()
            }
        };
        if let Some(id) = activated {
            self.capture = None;
            self.focused = Some(id);
        }
        Response {
            activated,
            handled,
            redraw: activated.is_some() || before != self.styles(),
        }
    }
}
