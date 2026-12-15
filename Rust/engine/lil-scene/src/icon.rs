//! Small monochrome vector icons. Each icon occupies one clipped quad.

use crate::{Color, Command, Quad, Rect, Scene};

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
        if color.a <= 0.0 || !color.a.is_finite() {
            return;
        }
        let side = bounds.w.min(bounds.h);
        let square = Rect::new(
            bounds.x + (bounds.w - side) * 0.5,
            bounds.y + (bounds.h - side) * 0.5,
            side,
            side,
        );
        if let Some(clip) = self.clip.intersection(square) {
            self.commands.push(Command::Quad(Quad {
                bounds: square,
                clip,
                fill: color,
                radius: 0.0,
                border: 0.0,
                stroke: Color::TRANSPARENT,
                icon: Some(icon),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
