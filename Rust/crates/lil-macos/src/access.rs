//! Stable identities let AppKit keep the same accessibility elements as their
//! rectangles move. The window responds to activation through [crate::window::Input].

use lil_scene::Rect;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    kind: u32,
    id: u32,
    bounds: [f32; 4],
}

impl Item {
    pub fn tab(id: u32, rect: Rect) -> Self {
        Self {
            kind: 1,
            id,
            bounds: rect.components(),
        }
    }

    pub fn pane(id: u32, rect: Rect) -> Self {
        Self {
            kind: 2,
            id,
            bounds: rect.components(),
        }
    }
}

unsafe extern "C" {
    fn lil_window_accessibility(items: *const Item, count: usize, active: u32, focused: u32);
}

/// Publish live controls in reading order, tabs first. Called on the main thread.
pub fn publish(items: &[Item], active_tab: u32, focused_pane: u32) {
    // SAFETY: The macOS adapter reads count entries and copies them before returning.
    unsafe { lil_window_accessibility(items.as_ptr(), items.len(), active_tab, focused_pane) }
}
