//! One workspace and its input timeline. The caller supplies time, so the same
//! sequence can run in a window or in a test without a display.

#![forbid(unsafe_code)]

mod action;
mod pointer;

use std::time::Duration;

use lil_layout::{Rect, Workspace};

pub use action::Action;

#[derive(Default)]
pub struct Session {
    workspace: Workspace,
    time: Duration,
    capture: Option<pointer::Capture>,
}

impl Session {
    pub fn set_bounds(&mut self, bar: Rect, content: Rect) {
        self.workspace.set_bounds(bar, content);
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    pub fn time(&self) -> Duration {
        self.time
    }

    /// Advance to a display opportunity. Returns whether motion needs another frame.
    pub fn advance_to(&mut self, at: Duration) -> bool {
        let elapsed = at.saturating_sub(self.time);
        self.time = self.time.max(at);
        self.workspace.tick(elapsed.as_secs_f32())
    }

    /// Show the final layout immediately, keeping the input clock and any drag intact.
    pub fn finish_animations(&mut self) {
        self.workspace.finish_animations();
    }

    /// Each deliberate press or scripted action runs, even if two arrive together.
    pub fn dispatch(&mut self, at: Duration, action: Action) {
        self.input(at, action, false);
    }

    /// A held key can arrive faster than the tabs move. Returns whether it ran.
    pub fn repeat(&mut self, at: Duration, action: Action) -> bool {
        self.input(at, action, true)
    }

    fn advance_for_input(&mut self, at: Duration) {
        // Between the last frame and the input the old target was still in effect.
        // A late event runs at the current time. Never step back or tick between ties.
        if at > self.time {
            self.advance_to(at);
        }
    }

    fn input(&mut self, at: Duration, action: Action, repeated: bool) -> bool {
        self.advance_for_input(at);
        if repeated && !action.can_repeat(&self.workspace) {
            return false;
        }
        action.apply(&mut self.workspace);
        if matches!(self.capture, Some(pointer::Capture::TabDrag { .. }))
            && self.workspace.held_tab().is_none()
        {
            // Closing the held tab ends the drag even before the button comes up.
            self.capture = None;
        }
        true
    }
}
