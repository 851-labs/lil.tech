//! The prototype's colours.

use gpui::{Hsla, Rgba, hsla, rgb};

pub const WINDOW: u32 = 0x0c0c10;
pub const PANE: u32 = 0x16161c;
pub const PANE_FOCUSED: u32 = 0x1d1d26;
pub const BORDER: u32 = 0x2b2b36;
pub const TEXT: u32 = 0xe8e8f0;
pub const MUTED: u32 = 0x8b8b9c;
pub const ACCENT: u32 = 0x8fa2ff;
pub const TAB_ACTIVE: u32 = 0x262631;
pub const TAB_HOVER: u32 = 0x1a1a22;
pub const HUD: u32 = 0x2a2a37;

/// `a` at 0, `b` at 1.
pub fn mix(a: u32, b: u32, t: f32) -> Rgba {
    let (a, b, t) = (rgb(a), rgb(b), t.clamp(0.0, 1.0));
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

/// A colour of a pane's own, to tell panes apart while they move. Consecutive panes are a golden
/// angle apart around the colour wheel, so neighbours never look alike.
pub fn pane_color(id: u32) -> Hsla {
    hsla((id as f32 * 0.618_034).fract(), 0.72, 0.7, 1.0)
}
