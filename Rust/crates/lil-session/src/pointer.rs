//! The window hit-tests the press. The session keeps track of what the pointer
//! is holding, even after it leaves the original tab or divider.

use lil_layout::{Axis, DividerFrame, DividerId, PaneId, TabId};

use crate::Session;

const DRAG_THRESHOLD: f32 = 4.0;

#[derive(Clone, Copy)]
pub(super) enum Capture {
    TabPress {
        tab: TabId,
        x: f32,
    },
    TabDrag,
    Divider {
        id: DividerId,
        axis: Axis,
        grab: f32,
    },
}

impl Session {
    pub fn press_pane(&mut self, pane: PaneId) {
        self.workspace.focus_pane(pane);
    }

    pub fn press_tab(&mut self, tab: TabId, x: f32) {
        self.release_pointer();
        self.workspace.activate_tab(tab);
        self.capture = Some(Capture::TabPress { tab, x });
    }

    pub fn press_divider(&mut self, divider: DividerFrame, x: f32, y: f32) {
        self.release_pointer();
        let (start, len) = divider.rect.span(divider.axis);
        self.workspace.grab_divider(divider.id);
        self.capture = Some(Capture::Divider {
            id: divider.id,
            axis: divider.axis,
            grab: along(divider.axis, x, y) - (start + len / 2.0),
        });
    }

    pub fn dragged_divider(&self) -> Option<DividerId> {
        match self.capture {
            Some(Capture::Divider { id, .. }) => Some(id),
            _ => None,
        }
    }

    /// Coordinates are in window points. Returns whether the view needs a redraw.
    pub fn move_pointer(&mut self, x: f32, y: f32) -> bool {
        match self.capture {
            Some(Capture::TabPress { tab, x: start }) if (x - start).abs() > DRAG_THRESHOLD => {
                // Take hold at the current position so the tab doesn't jump four points.
                self.workspace.grab_tab(tab, x);
                self.capture = Some(Capture::TabDrag);
                self.workspace.drag_tab(x);
            }
            Some(Capture::TabDrag) => self.workspace.drag_tab(x),
            Some(Capture::Divider { id, axis, grab }) => {
                self.workspace.drag_divider(id, along(axis, x, y) - grab);
            }
            _ => return false,
        }
        true
    }

    /// Called on button-up or when the window notices that it missed the release.
    pub fn release_pointer(&mut self) -> bool {
        match self.capture.take() {
            Some(Capture::TabDrag) => self.workspace.release_tab(),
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
