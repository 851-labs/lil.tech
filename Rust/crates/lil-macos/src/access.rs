//! Stable identities let AppKit keep the same accessibility elements as their
//! rectangles move. The window responds to activation through [crate::window::Input].

use lil_scene::Rect;
use std::ffi::{CString, c_char};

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
    fn lil_window_options(
        items: *const Item,
        count: usize,
        labels: *const *const c_char,
        selected: u32,
    );
}

/// Publish live controls in reading order, tabs first. Called on the main thread.
pub fn publish(items: &[Item], active_tab: u32, focused_pane: u32) {
    // SAFETY: The macOS adapter reads count entries and copies them before returning.
    unsafe { lil_window_accessibility(items.as_ptr(), items.len(), active_tab, focused_pane) }
}

/// A modal list hides the workspace. Give each option a nonzero ID that
/// stays with the same label when the list is filtered or sorted.
pub fn publish_options<'a>(rows: impl Iterator<Item = (u32, &'a str, Rect, bool)>) {
    let mut items = Vec::new();
    let mut labels = Vec::new();
    let mut selected = 0;
    for (id, label, bounds, is_selected) in rows {
        let Ok(text) = CString::new(label) else {
            continue;
        };
        labels.push(text);
        items.push(Item {
            kind: 3,
            id,
            bounds: bounds.components(),
        });
        if is_selected {
            selected = id;
        }
    }
    let pointers: Vec<_> = labels.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: Each item has a corresponding UTF-8 string. Both buffers live
    // through the call, including when there are zero matches.
    unsafe { lil_window_options(items.as_ptr(), items.len(), pointers.as_ptr(), selected) }
}
