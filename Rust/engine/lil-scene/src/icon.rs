//! Small monochrome vector icons. Each icon occupies one clipped quad.

use crate::{Color, Command, Quad, Rect, Scene};
use std::borrow::Cow;

/// Stroke weight of a platform glyph. Regular matches the system body font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SymbolWeight {
    /// Ultra light.
    UltraLight,
    /// Thin.
    Thin,
    /// Light.
    Light,
    /// Regular.
    #[default]
    Regular,
    /// Medium.
    Medium,
    /// Semibold.
    Semibold,
    /// Bold.
    Bold,
    /// Heavy.
    Heavy,
    /// Black.
    Black,
}

/// A named system glyph, resolved by the active renderer. On macOS the
/// name is an SF Symbol. Other hosts can use the portable fallback icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// Name in the platform's catalog.
    pub name: Cow<'static, str>,
    /// Requested stroke weight.
    pub weight: SymbolWeight,
    /// What to draw if the name cannot be resolved.
    pub fallback: Option<Icon>,
}

impl Symbol {
    /// Request the platform's regular weight. Missing names draw nothing
    /// unless a [fallback](Self::fallback) is provided.
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            weight: SymbolWeight::Regular,
            fallback: None,
        }
    }

    /// Match the weight of adjacent text.
    #[must_use]
    pub fn weight(mut self, weight: SymbolWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Supply a portable vector icon for unsupported names or hosts.
    #[must_use]
    pub fn fallback(mut self, icon: Icon) -> Self {
        self.fallback = Some(icon);
        self
    }
}

/// An outline drawn in the caller's color, independent of the installed fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Icon {
    /// A sheet of paper with a folded upper-right corner.
    File = 1,
    /// A folder with a tab at the upper left.
    Folder = 2,
    /// A five-pointed star.
    Star = 3,
    /// A magnifying glass with its handle pointing down and right.
    Search = 4,
    /// A chevron pointing right.
    ChevronRight = 5,
    /// A chevron pointing left.
    ChevronLeft = 6,
}

impl Scene {
    /// Centre an icon in the largest square inside `bounds`, in window points.
    /// Clipping preserves the square's size and position. Skip the command if
    /// the square is fully clipped or the colour has nonpositive or nonfinite alpha.
    pub fn icon(&mut self, icon: Icon, bounds: Rect, color: Color) {
        if let Some(q) = self.icon_slot(Some(icon), bounds, color) {
            self.commands.push(Command::Quad(q));
        }
    }

    /// Center a tinted system glyph inside a square in window points.
    /// The renderer resolves the glyph at display scale.
    pub fn symbol(&mut self, symbol: Symbol, bounds: Rect, color: Color) {
        if let Some(slot) = self.icon_slot(symbol.fallback, bounds, color) {
            self.commands.push(Command::Symbol { symbol, slot });
        }
    }

    fn icon_slot(&self, icon: Option<Icon>, bounds: Rect, color: Color) -> Option<Quad> {
        if color.a <= 0.0 || !color.a.is_finite() {
            return None;
        }
        let side = bounds.w.min(bounds.h);
        let square = Rect::new(
            bounds.x + (bounds.w - side) * 0.5,
            bounds.y + (bounds.h - side) * 0.5,
            side,
            side,
        );
        let clip = self.clip.intersection(square)?;
        Some(Quad {
            bounds: square,
            clip,
            fill: color,
            radius: 0.0,
            border: 0.0,
            stroke: Color::TRANSPARENT,
            icon,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_fallback_uses_the_same_clip_position_and_tint() {
        let bounds = Rect::new(10., 20., 40., 24.);
        let mut scene = Scene::new(bounds);
        let symbol = Symbol::new("folder.fill")
            .weight(SymbolWeight::Semibold)
            .fallback(Icon::Folder);
        let tint = Color::rgb(0x504ae2);
        scene.with_clip(Rect::new(10., 28., 20., 18.), |s| {
            s.symbol(symbol.clone(), bounds, tint);
            s.icon(Icon::Folder, bounds, tint);
        });
        let [
            Command::Symbol {
                symbol: requested,
                slot,
            },
            Command::Quad(icon),
        ] = scene.commands()
        else {
            panic!("expected glyph and vector fallback")
        };
        assert_eq!(requested, &symbol);
        assert_eq!(slot, icon);
    }

    #[test]
    fn a_clip_trims_the_ink_without_moving_the_icon() {
        let bounds = Rect::new(10., 20., 40., 24.);
        let mut scene = Scene::new(bounds);
        let ink = Color::rgb(0x504ae2);
        scene.with_clip(Rect::new(10., 28., 20., 18.), |s| {
            s.icon(Icon::Search, bounds, ink);
        });
        let [Command::Quad(quad)] = scene.commands() else {
            panic!("one icon should be one draw instance");
        };
        assert_eq!(quad.icon, Some(Icon::Search));
        assert_eq!(quad.fill, ink);
        assert_eq!(quad.bounds, Rect::new(18., 20., 24., 24.));
        assert_eq!(quad.clip, Rect::new(18., 28., 12., 16.));
    }

    #[test]
    fn empty_and_invisible_icons_are_omitted() {
        let bounds = Rect::new(0., 0., 40., 24.);
        let mut scene = Scene::new(bounds);
        let ink = Color::rgb(0x23242b);
        scene.icon(Icon::Star, bounds, Color::TRANSPARENT);
        scene.icon(Icon::Folder, Rect::default(), ink);
        scene.icon(
            Icon::File,
            Rect {
                w: f32::NAN,
                ..bounds
            },
            ink,
        );
        scene.with_clip(Rect::new(0., 0., 6., 24.), |s| {
            s.icon(Icon::File, bounds, ink);
        });
        assert!(scene.commands().is_empty());
    }
}
