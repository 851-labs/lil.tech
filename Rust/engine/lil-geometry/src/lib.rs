//! Window geometry shared by layout, hit testing and drawing.
//!
//! When two buttons touch, which one gets a click on the shared edge?
//! [`Rect::contains`] includes the top and left edges of each rectangle.
//!
//! ```
//! use lil_geometry::Rect;
//!
//! let left = Rect::new(0.0, 0.0, 80.0, 28.0);
//! let right = left.translated(80.0, 0.0);
//! assert!(!left.contains(80.0, 14.0));
//! assert!(right.contains(80.0, 14.0));
//! ```

#![forbid(unsafe_code)]

/// A rectangle in window points: `x` grows to the right and `y` grows downwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// A shared edge belongs to the rectangle on the right or below.
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }

    /// Edges that only touch have no area to draw.
    pub fn intersection(self, other: Self) -> Option<Self> {
        let valid = |r: Self| {
            r.x.is_finite() && r.y.is_finite() && r.right().is_finite() && r.bottom().is_finite()
        };
        if !valid(self) || !valid(other) {
            return None;
        }
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = self.right().min(other.right()) - x;
        let h = self.bottom().min(other.bottom()) - y;
        (w > 0.0 && h > 0.0).then(|| Self::new(x, y, w, h))
    }

    /// Shrinks every side by `by`, down to nothing around the centre.
    pub fn inset(&self, by: f32) -> Self {
        let dx = by.min(self.w / 2.0);
        let dy = by.min(self.h / 2.0);
        Self::new(
            self.x + dx,
            self.y + dy,
            self.w - 2.0 * dx,
            self.h - 2.0 * dy,
        )
    }

    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// This rectangle at `t` = 0, `other` at `t` = 1.
    pub fn lerp(&self, other: Rect, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            mix(self.x, other.x),
            mix(self.y, other.y),
            mix(self.w, other.w),
            mix(self.h, other.h),
        )
    }

    pub fn components(&self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }

    /// Where the rectangle starts along `axis`, and how long it is.
    pub fn span(&self, axis: Axis) -> (f32, f32) {
        match axis {
            Axis::Horizontal => (self.x, self.w),
            Axis::Vertical => (self.y, self.h),
        }
    }

    /// The same rectangle with another start and length along `axis`.
    pub fn with_span(&self, axis: Axis, start: f32, len: f32) -> Self {
        match axis {
            Axis::Horizontal => Self::new(start, self.y, len, self.h),
            Axis::Vertical => Self::new(self.x, start, self.w, len),
        }
    }
}

/// The axis along which rectangles are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Side by side.
    Horizontal,
    /// One above the other.
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ];

    pub fn axis(self) -> Axis {
        match self {
            Direction::Left | Direction::Right => Axis::Horizontal,
            Direction::Up | Direction::Down => Axis::Vertical,
        }
    }

    /// Right and down: the way positions grow.
    pub fn is_forward(self) -> bool {
        matches!(self, Direction::Right | Direction::Down)
    }
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn a_shared_edge_has_one_owner_and_no_area() {
        let left = Rect::new(-4., 0., 7.5, 5.);
        let right = Rect::new(3.5, 0., 8., 5.);
        assert!(!left.contains(3.5, 0.));
        assert!(right.contains(3.5, 0.));
        assert!(!right.contains(3.5, 5.));
        assert_eq!(left.intersection(right), None);
    }

    #[test]
    fn clip_fractional_coordinates_before_rounding_to_pixels() {
        let a = Rect::new(-5., -1., 5.5, 8.);
        let b = Rect::new(0., 0., 8., 9.);
        assert_eq!(a.intersection(b), Some(Rect::new(0., 0., 0.5, 7.)));
        assert_eq!(a.intersection(b), b.intersection(a));
        for w in [f32::NAN, f32::INFINITY, -1., 0.] {
            assert_eq!(a.intersection(Rect { w, ..b }), None);
        }
    }
}
