//! Tab and split-pane layout for the lil desktop.
//!
//! A [`Workspace`] takes operations and time and gives back rectangles.
//! The desktop decides how to draw them. Apps hosted inside a pane only
//! need its bounds.
//!
//! ```
//! use lil_layout::{Direction, Rect, Workspace};
//!
//! let mut desktop = Workspace::default();
//! desktop.set_bounds(Rect::default(), Rect::new(0.0, 0.0, 800.0, 600.0));
//! let right = desktop.split(Direction::Right);
//! assert_eq!(desktop.focused_pane(), right);
//! assert_eq!(desktop.settled_panes().len(), 2);
//! ```

mod tree;
mod workspace;

pub use lil_geometry::{Axis, Direction, Rect};
pub use tree::{DividerId, PaneId};
pub use workspace::{
    Config, ContentFrame, DividerFrame, Frame, PaneFrame, TabFrame, TabId, Workspace,
};

use lil_motion::{Spring, SpringParams};

/// Both paths visit the same springs, including in tabs outside the viewport.
#[derive(Clone, Copy)]
enum Step {
    Advance(f32),
    Finish,
}

impl Step {
    fn apply(self, spring: &mut Spring, params: SpringParams, precision: f32) -> bool {
        match self {
            Self::Advance(dt) => spring.step(dt, params, precision),
            Self::Finish => {
                spring.finish();
                false
            }
        }
    }
}
