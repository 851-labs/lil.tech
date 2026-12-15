//! Input and commands for one lil desktop workspace.
//!
//! The desktop uses [`Session`] to decide which pane receives input, how
//! held shortcuts repeat and when a tab press becomes a drag. The caller
//! supplies the time so a window and a headless test can replay the same events.
//!
//! ```
//! use lil_session::{Action, Session};
//! use std::time::Duration;
//!
//! let mut desktop = Session::default();
//! let first = desktop.selection().active_tab;
//! desktop.dispatch(Duration::ZERO, Action::NewTab);
//! assert_ne!(desktop.selection().active_tab, first);
//! desktop.select_tab(Duration::from_millis(65), first).unwrap();
//! assert_eq!(desktop.selection().active_tab, first);
//! ```

#![forbid(unsafe_code)]

mod action;
pub mod catalog;
pub mod control;
mod pointer;

use std::{fmt, time::Duration};

use lil_layout::{PaneId, Rect, TabId, Workspace};

pub use action::Action;

/// Where the next pane operation will go, even while the view is moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub active_tab: TabId,
    pub focused_pane: PaneId,
}

/// The requested tab has closed or was never open in this workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabGone(pub TabId);

impl fmt::Display for TabGone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(TabId(id)) = self;
        write!(f, "tab {id} is not open in this workspace")
    }
}

impl std::error::Error for TabGone {}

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

    /// Reads the current tab and focus without advancing time or drawing a frame.
    pub fn selection(&self) -> Selection {
        Selection {
            active_tab: self.workspace.active_tab(),
            focused_pane: self.workspace.focused_pane(),
        }
    }

    /// Selects a tab by its ID from [`Workspace::tab_ids`], in this session only.
    /// Advances to the input time even if the tab has already closed.
    pub fn select_tab(&mut self, at: Duration, tab: TabId) -> Result<Selection, TabGone> {
        self.advance_for_input(at);
        if !self.workspace.activate_tab(tab) {
            return Err(TabGone(tab));
        }
        Ok(self.selection())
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
