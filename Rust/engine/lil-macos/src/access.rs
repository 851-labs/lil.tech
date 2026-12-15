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

/// A row and a button share one action namespace. Text is read-only.
/// Give each label a stable ID across filtering and layout changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control<'a> {
    Row(u32, &'a str, Rect, bool),
    Button(u32, &'a str, Rect),
    Text(u32, &'a str, Rect),
}

unsafe extern "C" {
    fn lil_window_accessibility(
        items: *const Item,
        count: usize,
        active: u32,
        focused: u32,
        labels: *const *const c_char,
        selected_row: u32,
    );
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
    unsafe {
        lil_window_accessibility(
            items.as_ptr(),
            items.len(),
            active_tab,
            focused_pane,
            std::ptr::null(),
            0,
        )
    }
}

/// Publish pane controls alongside the tabs and panes in a single update.
pub fn publish_controls(items: Vec<Item>, active: u32, focused: u32, controls: &[Control<'_>]) {
    if controls.is_empty() {
        return publish(&items, active, focused);
    }
    send(items, Some((active, focused)), controls.iter().copied());
}

/// A modal list hides the workspace. Give each option a nonzero ID that
/// stays with the same label when the list is filtered or sorted.
pub fn publish_options<'a>(rows: impl Iterator<Item = (u32, &'a str, Rect, bool)>) {
    let options = rows.map(|(id, label, rect, selected)| Control::Row(id, label, rect, selected));
    send(Vec::new(), None, options);
}

fn send<'a>(
    mut items: Vec<Item>,
    workspace: Option<(u32, u32)>,
    controls: impl Iterator<Item = Control<'a>>,
) {
    let mut labels = vec![std::ptr::null(); items.len()];
    let mut storage = Vec::new();
    let mut selected = 0;
    let row = if workspace.is_some() { 4 } else { 3 };
    for control in controls {
        let (kind, id, label, rect, chosen) = match control {
            Control::Row(id, label, rect, chosen) => (row, id, label, rect, chosen),
            Control::Button(id, label, rect) => (5, id, label, rect, false),
            Control::Text(id, label, rect) => (6, id, label, rect, false),
        };
        let Ok(text) = CString::new(label) else {
            continue;
        };
        labels.push(text.as_ptr());
        storage.push(text);
        items.push(Item {
            kind,
            id,
            bounds: rect.components(),
        });
        if chosen {
            selected = id;
        }
    }
    // SAFETY: Each pointer is null or borrows a C string kept alive by storage.
    // AppKit copies both arrays of items.len() entries during this call.
    let (ptr, count, strings) = (items.as_ptr(), items.len(), labels.as_ptr());
    unsafe {
        match workspace {
            Some((tab, pane)) => lil_window_accessibility(ptr, count, tab, pane, strings, selected),
            None => lil_window_options(ptr, count, strings, selected),
        }
    }
}
