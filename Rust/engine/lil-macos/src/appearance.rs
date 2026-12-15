//! A snapshot of the current window's system colors and text metrics.

use lil_scene::Color;

/// Named colors resolved in the window's effective appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum SystemColor {
    /// Window background.
    Window,
    /// Document background.
    Content,
    /// Background of a control.
    Control,
    /// Primary label.
    Label,
    /// Secondary label.
    Secondary,
    /// Hairline between rows.
    Separator,
    /// User's preferred accent.
    Accent,
    /// Highlight for a selected row.
    Selection,
    /// Foreground of the selected row.
    SelectedText,
    /// System blue.
    Blue,
    /// System green.
    Green,
    /// System orange.
    Orange,
    /// System purple.
    Purple,
    /// System red.
    Red,
    /// System yellow.
    Yellow,
    /// Keyboard focus indicator.
    Focus,
}

/// Resolved colors in sRGB, accessibility preferences and system type sizes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Appearance {
    colors: [[u8; 4]; 16],
    /// Preferred body size in points.
    pub body: f32,
    /// Preferred caption size in points.
    pub caption: f32,
    /// Whether the window uses a dark appearance.
    pub dark: bool,
    /// The system Increase Contrast preference.
    pub increase_contrast: bool,
    /// The system Reduce Transparency preference.
    pub reduce_transparency: bool,
}

const _: () = assert!(size_of::<Appearance>() == 76);

impl Appearance {
    /// Read the cached palette from a live window on the main thread.
    pub fn current() -> Option<Self> {
        let mut result = Self::default();
        // SAFETY: AppKit copies the snapshot into this value during the call.
        unsafe { lil_window_appearance(&mut result) }.then_some(result)
    }

    /// Resolve a preview palette on the main thread, without changing desktop
    /// preferences. Pass None to follow the application's effective appearance.
    pub fn preview(dark: Option<bool>) -> Option<Self> {
        let mut result = Self::default();
        // SAFETY: the palette is initialized by value with no retained pointers.
        unsafe { lil_preview_appearance(&mut result, dark.map_or(-1, i32::from)) }.then_some(result)
    }

    /// Resolve one of the named system colors, including its alpha.
    pub fn color(self, name: SystemColor) -> Color {
        let [r, g, b, a] = self.colors[name as usize].map(|c| c as f32 / 255.);
        Color { r, g, b, a }
    }
}

unsafe extern "C" {
    fn lil_window_appearance(out: *mut Appearance) -> bool;
    fn lil_preview_appearance(out: *mut Appearance, mode: i32) -> bool;
}
