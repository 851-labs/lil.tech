//! Window-specific values for apps that opt into the host's appearance.
use crate::Color;

/// System colors and text metrics for the current window. Resolve these
/// inside [App::view](crate::App::view) so appearance changes take effect
/// without restarting the app. Colors may be translucent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemStyle {
    /// Window background.
    pub window: Color,
    /// Document background.
    pub content: Color,
    /// Control background.
    pub control: Color,
    /// Standard text.
    pub text: Color,
    /// Secondary text.
    pub secondary: Color,
    /// Divider between adjacent rows.
    pub separator: Color,
    /// User's accent color.
    pub accent: Color,
    /// Fill of a selected row.
    pub selection: Color,
    /// Text over a selection.
    pub selected_text: Color,
    /// System blue.
    pub blue: Color,
    /// System green.
    pub green: Color,
    /// System orange.
    pub orange: Color,
    /// System purple.
    pub purple: Color,
    /// System red.
    pub red: Color,
    /// System yellow.
    pub yellow: Color,
    /// Keyboard focus ring.
    pub focus: Color,
    /// Body font size in points.
    pub body: f32,
    /// Caption font size in points.
    pub caption: f32,
    /// Dark appearance.
    pub dark: bool,
    /// Use higher contrast for custom elements.
    pub increase_contrast: bool,
    /// Prefer solid surfaces.
    pub reduce_transparency: bool,
}
