//! lil's window manager: tabs, each divided into panes by splits, and how all of it moves.
//!
//! There's no drawing here and no GPUI: a [`Workspace`] takes operations and time, and gives
//! back rectangles. `lil-app` draws them.

mod geometry;
mod tree;
mod workspace;

pub use geometry::{Axis, Direction, Rect};
pub use tree::{DividerId, PaneId};
pub use workspace::{
    Config, ContentFrame, DividerFrame, Frame, PaneFrame, TabFrame, TabId, Workspace,
};
