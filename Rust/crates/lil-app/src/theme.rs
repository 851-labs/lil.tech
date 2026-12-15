//! Colours for the multiplexer.

use lil_scene::Color;

pub const WINDOW: Color = Color::rgb(0x0c0c10);
pub const PANE: Color = Color::rgb(0x16161c);
pub const PANE_FOCUSED: Color = Color::rgb(0x1d1d26);
pub const BORDER: Color = Color::rgb(0x2b2b36);
pub const TEXT: Color = Color::rgb(0xe8e8f0);
pub const MUTED: Color = Color::rgb(0x8b8b9c);
pub const ACCENT: Color = Color::rgb(0x8fa2ff);
pub const TAB_ACTIVE: Color = Color::rgb(0x262631);
pub const TAB_HOVER: Color = Color::rgb(0x1a1a22);

/// A pane keeps its colour while it moves. Successive hues are a golden angle
/// apart, with saturation 72% and lightness 70%.
pub fn pane_color(id: u32) -> Color {
    let hue = (id as f32 * 0.618_034).fract();
    let channel = |offset: f32| {
        let k = (offset + 12.0 * hue) % 12.0;
        0.7 - 0.72 * 0.3 * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Color {
        r: channel(0.0),
        g: channel(8.0),
        b: channel(4.0),
        a: 1.0,
    }
}
