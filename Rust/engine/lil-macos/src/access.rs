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
    fn lil_window_view_accessibility(
        items: *const Item,
        count: usize,
        labels: *const *const c_char,
        focused: u32,
    );
    fn lil_window_options(
        items: *const Item,
        count: usize,
        labels: *const *const c_char,
        selected: u32,
    );
}

/// A label, button, switch or radio button in a standalone window. Controls
/// share one ID space. Keep the ID when the label, position or value changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewControl<'a> {
    item: Item,
    label: &'a str,
}

impl<'a> ViewControl<'a> {
    // Native access.h keeps state separate from identity in the upper bits.
    const CHECKED: u32 = 1 << 8;
    const DISABLED: u32 = 1 << 9;

    pub fn label(id: u32, text: &'a str, bounds: Rect) -> Self {
        Self::new(6, id, text, bounds)
    }

    pub fn button(id: u32, label: &'a str, bounds: Rect, enabled: bool) -> Self {
        Self::new(5 | Self::state(false, enabled), id, label, bounds)
    }

    pub fn toggle(id: u32, label: &'a str, bounds: Rect, checked: bool, enabled: bool) -> Self {
        Self::new(7 | Self::state(checked, enabled), id, label, bounds)
    }

    /// One radio button. Use the option's plain label. Its selected state is
    /// announced separately and is independent of keyboard focus.
    pub fn choice(id: u32, label: &'a str, bounds: Rect, selected: bool, enabled: bool) -> Self {
        Self::new(8 | Self::state(selected, enabled), id, label, bounds)
    }

    fn state(checked: bool, enabled: bool) -> u32 {
        let value = if checked { Self::CHECKED } else { 0 };
        if enabled {
            value
        } else {
            value | Self::DISABLED
        }
    }

    fn new(kind: u32, id: u32, label: &'a str, bounds: Rect) -> Self {
        Self {
            item: Item {
                kind,
                id,
                bounds: bounds.components(),
            },
            label,
        }
    }
}

/// Publish a standalone group of [Control::Text] and [Control::Button].
/// Rows belong to workspace or palette views. For switches, radio buttons
/// and disabled controls use [publish_view_controls].
pub fn publish_view(controls: &[Control<'_>], focused: Option<u32>) {
    let controls = controls.iter().filter_map(|&control| match control {
        Control::Text(id, text, bounds) => Some(ViewControl::label(id, text, bounds)),
        Control::Button(id, label, bounds) => Some(ViewControl::button(id, label, bounds, true)),
        Control::Row(..) => None,
    });
    send_view(controls, focused);
}

/// Publish the visible controls in reading order on the main thread. Publish
/// an empty slice when the controls disappear. Zero and repeated IDs are
/// omitted. A missing, disabled or noninteractive focus ID clears focus.
///
/// Enabled actions send [Input::ActivateControl](crate::window::Input::ActivateControl).
/// Apply the action in the app and publish the updated value on the next draw.
pub fn publish_view_controls(controls: &[ViewControl<'_>], focused: Option<u32>) {
    send_view(controls.iter().copied(), focused);
}

fn send_view<'a>(controls: impl Iterator<Item = ViewControl<'a>>, focused: Option<u32>) {
    let mut items = Vec::new();
    let mut strings = Vec::new();
    for control in controls {
        items.push(control.item);
        // Keep invalid entries until native ID validation, so a duplicate
        // with an invalid string cannot leave its other occurrence active.
        strings.push(CString::new(control.label).ok());
    }
    let labels: Vec<_> = strings
        .iter()
        .map(|s| s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()))
        .collect();
    // SAFETY: Each pointer is null or borrows from strings. Both arrays
    // contain items.len() entries and AppKit copies them before returning.
    unsafe {
        lil_window_view_accessibility(
            items.as_ptr(),
            items.len(),
            labels.as_ptr(),
            focused.unwrap_or(0),
        );
    }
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
