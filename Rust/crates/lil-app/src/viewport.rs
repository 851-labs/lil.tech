//! Window geometry used by both the native and headless sessions.

use lil_layout::Rect;

pub const TITLE_BAR: f32 = 44.0;
const TABS_LEFT: f32 = 84.0; // Leave room for the window buttons.
pub const TABS_RIGHT: f32 = 150.0; // Leave room for the slow motion badge.
const MARGIN: f32 = 6.0;

/// The tab strip and pane area passed to the session.
pub fn bounds(width: f32, height: f32) -> (Rect, Rect) {
    let top = TITLE_BAR - 2.0;
    (
        Rect::new(
            TABS_LEFT,
            8.0,
            (width - TABS_LEFT - TABS_RIGHT).max(0.0),
            TITLE_BAR - 16.0,
        ),
        Rect::new(
            MARGIN,
            top,
            (width - 2.0 * MARGIN).max(0.0),
            (height - top - MARGIN).max(0.0),
        ),
    )
}
