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

pub use icon::Icon;
pub use lil_geometry::Rect;

/// Straight RGBA, each channel from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    /// An opaque colour from `0xRRGGBB`.
    pub const fn rgb(value: u32) -> Self {
        let [_, r, g, b] = value.to_be_bytes();
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    pub fn opacity(self, factor: f32) -> Self {
        Self {
            a: self.a * factor.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Mixes all four channels, from this colour at 0 to `other` at 1.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub bounds: Rect,
    pub clip: Rect,
    pub fill: Color,
    pub radius: f32,
    /// Width of the stroke inside the rounded rectangle.
    pub border: f32,
    pub stroke: Color,
    /// An icon uses the fill as its ink and the bounds as its square canvas.
    pub icon: Option<Icon>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How a single line uses its layout width. An ancestor clip never changes
/// where the ellipsis belongs as a row scrolls into view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    #[default]
    Clip,
    Ellipsis,
}

/// A single line centred vertically in `bounds`, with horizontal alignment set by `align`.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub bounds: Rect,
    pub clip: Rect,
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub align: Align,
    pub overflow: TextOverflow,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Quad(Quad),
    Text(Text),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    viewport: Rect,
    clip: Rect,
    commands: Vec<Command>,
}

impl Scene {
    pub fn new(viewport: Rect) -> Self {
        Self {
            viewport,
            clip: viewport,
            commands: Vec::new(),
        }
    }

    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Restrict drawing to the part of `rect` still visible through the enclosing clips.
    /// Skip the closure when none of it is visible.
    pub fn with_clip(&mut self, rect: Rect, draw: impl FnOnce(&mut Self)) {
        let previous = self.clip;
        if let Some(clip) = previous.intersection(rect) {
            self.clip = clip;
            draw(self);
            self.clip = previous;
        }
    }

    pub fn rect(&mut self, bounds: Rect, fill: Color) {
        self.quad(bounds, fill, 0.0, 0.0, Color::TRANSPARENT);
    }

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

    /// Record the full string and let the renderer fit it using its own fonts.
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
        let Some(clip) = self.clip.intersection(bounds) else {
            return;
        };
        if size <= 0.0 || !size.is_finite() || color.a <= 0.0 {
            return;
        }
        let text = text.into();
        if !text.is_empty() {
            self.commands.push(Command::Text(Text {
                bounds,
                clip,
                text,
                size,
                color,
                bold,
                align,
                overflow,
            }));
        }
    }
}
