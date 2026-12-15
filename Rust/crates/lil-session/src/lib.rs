//! One workspace and its input timeline. The caller supplies time, so the same
//! sequence can run in a window or in a test without a display.

#![forbid(unsafe_code)]

use std::time::Duration;

use lil_layout::{Rect, Workspace};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    NewTab,
    NextTab {
        forward: bool,
    },
    /// The tab at this place in the tab bar, counting from zero.
    GoToTab(usize),
}

#[derive(Default)]
pub struct Session {
    workspace: Workspace,
    time: Duration,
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

    /// Each deliberate press or scripted action runs, even if two arrive together.
    pub fn dispatch(&mut self, at: Duration, action: Action) {
        self.input(at, action, false);
    }

    /// A held key can arrive faster than the tabs move. Returns whether it ran.
    pub fn repeat(&mut self, at: Duration, action: Action) -> bool {
        self.input(at, action, true)
    }

    fn input(&mut self, at: Duration, action: Action, repeated: bool) -> bool {
        // Between the last frame and the input the old target was still in effect.
        // A late event runs at the current time. Never step back or tick between ties.
        if at > self.time {
            self.advance_to(at);
        }
        if repeated {
            let ready = match action {
                Action::NewTab | Action::NextTab { .. } => self.workspace.shows_active_tab(),
                Action::GoToTab(_) => false,
            };
            if !ready {
                return false;
            }
        }
        match action {
            Action::NewTab => {
                self.workspace.new_tab();
            }
            Action::NextTab { forward } => self.workspace.next_tab(forward),
            Action::GoToTab(index) => self.workspace.go_to_tab(index),
        }
        true
    }
}
