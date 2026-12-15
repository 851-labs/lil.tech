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
    pub id: u32,
    pub bounds: Rect,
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
    Press {
        x: f32,
        y: f32,
    },
    /// `pressed` is the current primary button state. A move with it up ends a
    /// missed drag without activating anything.
    Move {
        x: f32,
        y: f32,
        pressed: bool,
    },
    Release {
        x: f32,
        y: f32,
    },
    /// Clear pointer state on capture loss. Keyboard focus survives.
    Cancel,
    /// Move keyboard focus, wrapping at either end. Shift-Tab goes in reverse.
    Tab {
        reverse: bool,
    },
    Return {
        repeated: bool,
    },
    Space {
        repeated: bool,
    },
    /// An accessibility action for a specific button in the current frame.
    Activate(u32),
}

/// One event's result. Activation is delivered once, never stored in widget state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub activated: Option<u32>,
    pub handled: bool,
    /// An interaction style changed or the app received an activation.
    pub redraw: bool,
}

/// Interaction styles for one button. A captured button looks pressed only
/// while the pointer is over its current visible bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub hovered: bool,
    pub pressed: bool,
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

    pub fn focused(&self) -> Option<u32> {
        self.focused
    }

    /// Give an enabled target keyboard focus without activating it. A focus
    /// change cancels any pending click. Invalid requests leave focus alone.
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
