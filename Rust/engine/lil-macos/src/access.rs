//! Publish accessibility elements for the active AppKit window.
//!
//! Each update replaces the previous list. Publish on the main thread while
//! the window is running. Other calls have no effect.
//! Rectangles use points measured right and down from the content area's top left.
//! AppKit clips each frame to the window and copies labels during the call.
//! Controls with an embedded NUL in their label are omitted.
//!
//! Keep IDs stable as elements move. Handle activation requests in
//! [`Window::input`](crate::window::Window::input) and publish the new state.

use lil_scene::Rect;
use std::ffi::{CString, c_char};

/// A workspace tab or pane. Give each tab a distinct ID and do the same for
/// panes. A tab and a pane may share an ID.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    kind: u32,
    id: u32,
    bounds: [f32; 4],
}

impl Item {
    /// A tab labeled `Tab` followed by its ID. Pressing it sends
    /// [`Input::ActivateTab`](crate::window::Input::ActivateTab).
    pub fn tab(id: u32, rect: Rect) -> Self {
        Self {
            kind: 1,
            id,
            bounds: rect.components(),
        }
    }

    /// A pane labeled `Pane` followed by its ID. Pressing it or requesting focus sends
    /// [`Input::FocusPane`](crate::window::Input::FocusPane).
    pub fn pane(id: u32, rect: Rect) -> Self {
        Self {
            kind: 2,
            id,
            bounds: rect.components(),
        }
    }
}

/// A pane control for [`publish_controls`]. Rows and buttons both send
/// [`Input::ActivateControl`](crate::window::Input::ActivateControl), so give
/// each action a distinct ID.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control<'a> {
    /// A selectable row with its nonzero ID, label, bounds and selection flag.
    Row(u32, &'a str, Rect, bool),
    /// A button with its ID, label and bounds.
    Button(u32, &'a str, Rect),
    /// Read-only text with its ID, content and bounds.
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
        values: *const *const c_char,
        focused: u32,
    );
    fn lil_window_options(
        items: *const Item,
        count: usize,
        labels: *const *const c_char,
        selected: u32,
    );
}

/// A standalone control for [`publish_view_controls`]. Give each control a
/// unique nonzero ID and keep it when the label, position or value changes.
/// Disabled controls stay visible to assistive technology and reject presses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewControl<'a> {
    item: Item,
    label: &'a str,
    value: Option<&'a str>,
}

impl<'a> ViewControl<'a> {
    // Native access.h keeps state separate from identity in the upper bits.
    const CHECKED: u32 = 1 << 8;
    const DISABLED: u32 = 1 << 9;

    /// Read-only text. A label cannot receive focus or handle a press.
    pub fn label(id: u32, text: &'a str, bounds: Rect) -> Self {
        Self::new(6, id, text, bounds)
    }

    /// A push button whose label describes its action.
    pub fn button(id: u32, label: &'a str, bounds: Rect, enabled: bool) -> Self {
        Self::new(5 | Self::state(false, enabled), id, label, bounds)
    }

    /// An unfocused single-line field. Its name and committed value are
    /// separate accessibility attributes. A press or focus request sends
    /// [`Input::ActivateControl`](crate::window::Input::ActivateControl).
    /// Replace this control with the native field when editing begins.
    pub fn field(id: u32, label: &'a str, bounds: Rect, value: &'a str) -> Self {
        Self {
            value: Some(value),
            ..Self::new(9, id, label, bounds)
        }
    }

    /// A switch. Supply its name in `label` and its on or off state in `checked`.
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
            value: None,
        }
    }
}

/// Publish a standalone group of [`Control::Text`] and [`Control::Button`].
/// `focused` identifies the focused button, if any. This skips rows and uses
/// the ID and focus rules of [`publish_view_controls`].
pub fn publish_view(controls: &[Control<'_>], focused: Option<u32>) {
    let controls = controls.iter().filter_map(|&control| match control {
        Control::Text(id, text, bounds) => Some(ViewControl::label(id, text, bounds)),
        Control::Button(id, label, bounds) => Some(ViewControl::button(id, label, bounds, true)),
        Control::Row(..) => None,
    });
    send_view(controls, focused);
}

/// Publish visible standalone controls in reading order. An empty slice
/// clears the list. Zero IDs and all occurrences of repeated IDs are omitted.
/// Pass `None` for no focused control. A missing, disabled or read-only
/// control also clears the reported focus.
///
/// Enabled actions send [`Input::ActivateControl`](crate::window::Input::ActivateControl).
/// Apply the action in the app and publish the updated value on the next draw.
pub fn publish_view_controls(controls: &[ViewControl<'_>], focused: Option<u32>) {
    send_view(controls.iter().copied(), focused);
}

fn send_view<'a>(controls: impl Iterator<Item = ViewControl<'a>>, focused: Option<u32>) {
    let mut items = Vec::new();
    let mut labels = Vec::new();
    let mut values = Vec::new();
    let mut strings = Vec::new();
    let mut store = |s: &str| {
        let s = CString::new(s).ok()?;
        let ptr = s.as_ptr();
        strings.push(s);
        Some(ptr)
    };
    for control in controls {
        // Keep invalid entries until native ID validation, so a duplicate
        // with an invalid string cannot leave its other occurrence active.
        let mut label = store(control.label);
        if let Some(value) = control.value {
            if let Some(ptr) = store(value) {
                values.resize(items.len(), std::ptr::null());
                values.push(ptr);
            } else {
                label = None;
            }
        }
        labels.push(label.unwrap_or(std::ptr::null()));
        items.push(control.item);
    }
    // Allocate the parallel value array only for views containing fields.
    let value_ptrs = if values.is_empty() {
        std::ptr::null()
    } else {
        values.resize(items.len(), std::ptr::null());
        values.as_ptr()
    };
    // SAFETY: Each pointer is null or borrows from strings. Each non-null
    // array holds items.len() entries and AppKit copies them before returning.
    unsafe {
        lil_window_view_accessibility(
            items.as_ptr(),
            items.len(),
            labels.as_ptr(),
            value_ptrs,
            focused.unwrap_or(0),
        );
    }
}

/// Publish workspace tabs and panes in reading order, tabs first. Supply the
/// IDs of the selected tab and focused pane. An unmatched ID clears the
/// corresponding selection or focus.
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

/// Publish tabs and panes as in [`publish`], followed by their controls.
/// `active` identifies the selected tab and `focused` identifies the focused
/// pane. If several rows are marked selected, only the last is reported.
pub fn publish_controls(items: Vec<Item>, active: u32, focused: u32, controls: &[Control<'_>]) {
    if controls.is_empty() {
        return publish(&items, active, focused);
    }
    send(items, Some((active, focused)), controls.iter().copied());
}

/// Replace the workspace with a modal list. Each tuple supplies a nonzero
/// option ID, label, bounds and selection flag. Keep IDs stable when filtering
/// or sorting. If several options are selected, the last one is reported.
///
/// Pressing an option sends [`Input::ActivateOption`](crate::window::Input::ActivateOption).
/// Publish the workspace again when the list closes.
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
