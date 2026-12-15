//! One frame of drawing commands in window points, in back-to-front order.
//!
//! Each command keeps its original bounds and a separate clip. A label stays
//! centered in a button even if half of the button has scrolled out of view.
//!
//! ```
//! use lil_scene::{Color, Command, Rect, Scene};
//!
//! let mut scene = Scene::new(Rect::new(0.0, 0.0, 320.0, 180.0));
//! let button = Rect::new(-40.0, 8.0, 80.0, 28.0);
//! scene.rect(button, Color::rgb(0x3366cc));
//!
//! let [Command::Quad(quad)] = scene.commands() else { panic!() };
//! assert_eq!(quad.bounds, button);
//! assert_eq!(quad.clip, Rect::new(0.0, 8.0, 40.0, 28.0));
//! ```

#![forbid(unsafe_code)]

mod icon;

pub use icon::{Icon, Symbol, SymbolWeight};
pub use lil_geometry::Rect;

/// Straight RGBA, each channel from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// Red intensity.
    pub r: f32,
    /// Green intensity.
    pub g: f32,
    /// Blue intensity.
    pub b: f32,
    /// Opacity, from transparent at 0 to opaque at 1.
    pub a: f32,
}

impl Color {
    /// Transparent black, also the default colour.
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    /// An opaque colour from `0xRRGGBB`. The high byte is ignored.
    pub const fn rgb(value: u32) -> Self {
        let [_, r, g, b] = value.to_be_bytes();
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    /// Multiply the existing alpha by `factor` clamped to 0–1. RGB stays unchanged.
    pub fn opacity(self, factor: f32) -> Self {
        Self {
            a: self.a * factor.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Interpolate each RGBA channel from `self` at 0 to `other` at 1.
    /// Values of `t` outside this range use the nearer endpoint.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a * (1.0 - t) + b * t;
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }
}

/// A filled or outlined rectangle, or the square canvas for an [`Icon`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Original rectangle in window points, before clipping.
    pub bounds: Rect,
    /// Intersection of the rectangle with the viewport and enclosing clips.
    pub clip: Rect,
    /// Interior colour for a rectangle or ink colour for an icon.
    pub fill: Color,
    /// Corner radius in points. Zero gives square corners.
    pub radius: f32,
    /// Stroke width in points, measured inward from the edge.
    pub border: f32,
    /// Border colour. A zero-width border ignores this colour.
    pub stroke: Color,
    /// The outline to draw. `None` draws a rectangle.
    pub icon: Option<Icon>,
}

/// Horizontal alignment of a line within its original layout bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Start the line at the left edge.
    Left,
    /// Centre the line between the two edges.
    Center,
    /// End the line at the right edge.
    Right,
}

/// How a single line uses its layout width. An ancestor clip never changes
/// where the ellipsis belongs as a row scrolls into view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    /// Align the full line and clip any ink outside the bounds.
    #[default]
    Clip,
    /// Show a prefix followed by an ellipsis on overflow or a hard line break.
    /// If the ellipsis alone is too wide, the line is empty.
    Ellipsis,
}

/// A single line centred vertically in `bounds`, with horizontal alignment set by `align`.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// Layout rectangle in window points, used for alignment and fitting.
    pub bounds: Rect,
    /// Portion of the layout rectangle visible through all enclosing clips.
    pub clip: Rect,
    /// Full input string, including any text the renderer elides.
    pub text: String,
    /// Font size in points.
    pub size: f32,
    /// Foreground colour for the glyphs.
    pub color: Color,
    /// Request a bold font face.
    pub bold: bool,
    /// Use the host's monospaced system font for code.
    pub monospace: bool,
    /// Horizontal placement within [`bounds`](Self::bounds).
    pub align: Align,
    /// How the renderer fits the line to its layout width.
    pub overflow: TextOverflow,
}

/// One drawing operation in a [`Scene`].
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Paint a rectangle or icon.
    Quad(Quad),
    /// Paint a single line of text.
    Text(Text),
    /// A platform glyph. The slot carries the geometry, tint, clip and
    /// optional portable icon for hosts missing this glyph.
    Symbol {
        /// Name and weight requested by the app.
        symbol: Symbol,
        /// Paint this icon when the host has no matching symbol.
        slot: Quad,
    },
}

/// Drawing commands for a single frame. Later commands paint over earlier ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    viewport: Rect,
    clip: Rect,
    commands: Vec<Command>,
}

impl Scene {
    /// Start an empty frame with `viewport` as the initial clip in window points.
    pub fn new(viewport: Rect) -> Self {
        Self {
            viewport,
            clip: viewport,
            commands: Vec::new(),
        }
    }

    /// The original viewport, even inside [`with_clip`](Self::with_clip).
    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// Recorded operations in back-to-front drawing order.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Restrict drawing to the part of `rect` still visible through the enclosing clips.
    /// Skip the closure if the intersection has no area. Restore the previous
    /// clip when the closure returns. Coordinates stay in window points.
    pub fn with_clip(&mut self, rect: Rect, draw: impl FnOnce(&mut Self)) {
        let previous = self.clip;
        if let Some(clip) = previous.intersection(rect) {
            self.clip = clip;
            draw(self);
            self.clip = previous;
        }
    }

    /// Record a filled rectangle with square corners and no border.
    /// Skip transparent fills and rectangles outside the current clip.
    pub fn rect(&mut self, bounds: Rect, fill: Color) {
        self.quad(bounds, fill, 0.0, 0.0, Color::TRANSPARENT);
    }

    /// Record a rounded rectangle with an optional inner stroke.
    ///
    /// Clamp the radius and border width in points to the range from zero to
    /// half the shorter side of `bounds`. A visible stroke can surround a
    /// transparent fill. Skip the command if both are invisible or fully clipped.
    pub fn quad(&mut self, bounds: Rect, fill: Color, radius: f32, border: f32, stroke: Color) {
        let Some(clip) = self.clip.intersection(bounds) else {
            return;
        };
        let limit = bounds.w.min(bounds.h) * 0.5;
        let border = border.max(0.0).min(limit);
        if fill.a > 0.0 || (border > 0.0 && stroke.a > 0.0) {
            self.commands.push(Command::Quad(Quad {
                bounds,
                clip,
                fill,
                radius: radius.max(0.0).min(limit),
                border,
                stroke,
                icon: None,
            }));
        }
    }

    /// Record one vertically centred line with [`TextOverflow::Clip`].
    /// See [`text_with_overflow`](Self::text_with_overflow) for fitting options.
    pub fn text(
        &mut self,
        bounds: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
    ) {
        self.text_with_overflow(bounds, text, size, color, bold, align, TextOverflow::Clip);
    }

    /// Record one line of code in the system monospaced font, clipping overflow.
    pub fn monospace(
        &mut self,
        bounds: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) {
        if let Some(mut line) = self.line(bounds, text, size, color, align) {
            line.monospace = true;
            self.commands.push(Command::Text(line));
        }
    }

    /// Record a single line at the given font size in points. The renderer fits
    /// the full string to the width of `bounds` before applying the clip.
    ///
    /// Skip empty strings, transparent text, fully clipped bounds and font
    /// sizes that are nonpositive or nonfinite.
    #[allow(clippy::too_many_arguments)]
    pub fn text_with_overflow(
        &mut self,
        bounds: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
        overflow: TextOverflow,
    ) {
        if let Some(mut line) = self.line(bounds, text, size, color, align) {
            line.bold = bold;
            line.overflow = overflow;
            self.commands.push(Command::Text(line));
        }
    }

    fn line(
        &self,
        bounds: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) -> Option<Text> {
        let clip = self.clip.intersection(bounds)?;
        if size <= 0.0 || !size.is_finite() || color.a <= 0.0 {
            return None;
        }
        let text = text.into();
        (!text.is_empty()).then_some(Text {
            bounds,
            clip,
            text,
            size,
            color,
            bold: false,
            monospace: false,
            align,
            overflow: TextOverflow::Clip,
        })
    }
}
