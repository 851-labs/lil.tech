//! The window hit-tests the press. The session keeps track of what the pointer
//! is holding, even after it leaves the original tab or divider.

use std::time::Duration;

use lil_layout::{Axis, DividerFrame, DividerId, PaneId, TabId};

use crate::Session;

const DRAG_THRESHOLD: f32 = 4.0;
/// Average the speed over about 60 ms, limiting each sample to 4,000 points a second.
const SMOOTHING: f32 = 0.06;
const FASTEST: f32 = 4000.0;

#[derive(Clone, Copy)]
pub(super) enum Capture {
    TabPress {
        tab: TabId,
        x: f32,
    },
    TabDrag {
        last: Duration,
        velocity: f32,
    },
    Divider {
        id: DividerId,
        axis: Axis,
        grab: f32,
    },
}

impl Session {
    pub fn press_pane(&mut self, at: Duration, pane: PaneId) {
        self.cancel_pointer(at);
        self.workspace.focus_pane(pane);
    }

    pub fn press_tab(&mut self, at: Duration, tab: TabId, x: f32) {
        self.cancel_pointer(at);
        self.workspace.activate_tab(tab);
        if self.workspace.active_tab() == tab {
            self.capture = Some(Capture::TabPress { tab, x });
        }
    }

    pub fn press_divider(&mut self, at: Duration, divider: DividerFrame, x: f32, y: f32) {
        self.cancel_pointer(at);
        let (start, len) = divider.rect.span(divider.axis);
        self.workspace.grab_divider(divider.id);
        self.capture = Some(Capture::Divider {
            id: divider.id,
            axis: divider.axis,
            grab: along(divider.axis, x, y) - (start + len / 2.0),
        });
    }

    pub fn has_pointer_capture(&self) -> bool {
        self.capture.is_some()
    }

    pub fn dragged_divider(&self) -> Option<DividerId> {
        match self.capture {
            Some(Capture::Divider { id, .. }) => Some(id),
            _ => None,
        }
    }

    /// Coordinates are in window points. Returns whether the view needs a redraw.
    pub fn move_pointer(&mut self, at: Duration, x: f32, y: f32) -> bool {
        self.advance_for_input(at);
        match &mut self.capture {
            Some(Capture::TabPress { tab, x: start }) if (x - *start).abs() > DRAG_THRESHOLD => {
                // Take hold at the current position so the tab doesn't jump four points.
                self.workspace.grab_tab(*tab, x);
                if self.workspace.held_tab().is_none() {
                    self.capture = None;
                    return false;
                }
                self.capture = Some(Capture::TabDrag {
                    last: self.time,
                    velocity: 0.0,
                });
                self.workspace.drag_tab(x);
            }
            Some(Capture::TabDrag { last, velocity }) => {
                // Only pointer samples measure speed. A stationary sample (including button-up)
                // lets it decay, and tied events move the tab without inventing elapsed time.
                let dx = self.workspace.drag_tab(x);
                let dt = (self.time - *last).as_secs_f32();
                if dt > 0.0 {
                    let sample = (dx / dt).clamp(-FASTEST, FASTEST);
                    *velocity += (sample - *velocity) * (1.0 - (-dt / SMOOTHING).exp());
                    *last = self.time;
                }
            }
            Some(Capture::Divider { id, axis, grab }) => {
                self.workspace.drag_divider(*id, along(*axis, x, y) - *grab);
            }
            _ => return false,
        }
        true
    }

    /// Use the final position of a real button-up, even if the last move was elsewhere.
    pub fn release_pointer(&mut self, at: Duration, x: f32, y: f32) -> bool {
        if matches!(self.capture, Some(Capture::TabPress { .. })) {
            return self.cancel_pointer(at);
        }
        let changed = self.move_pointer(at, x, y);
        if let Some(Capture::TabDrag { velocity, .. }) = self.capture.take() {
            self.workspace.release_tab(velocity);
        }
        changed
    }

    /// The window missed the release. Drop the tab where it was last held, without a throw.
    pub fn cancel_pointer(&mut self, at: Duration) -> bool {
        self.advance_for_input(at);
        match self.capture.take() {
            Some(Capture::TabDrag { .. }) => self.workspace.release_tab(0.0),
            Some(Capture::Divider { .. }) => {}
            _ => return false,
        }
        true
    }
}

fn along(axis: Axis, x: f32, y: f32) -> f32 {
    match axis {
        Axis::Horizontal => x,
        Axis::Vertical => y,
    }
}
