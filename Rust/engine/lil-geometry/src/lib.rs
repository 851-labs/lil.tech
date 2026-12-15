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

/// A rectangle in window points. Coordinates increase to the right and down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge in points.
    pub x: f32,
    /// Top edge in points.
    pub y: f32,
    /// Width in points.
    pub w: f32,
    /// Height in points.
    pub h: f32,
}

impl Rect {
    /// Stores the top-left corner and size as supplied, even for negative widths or heights.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The horizontal coordinate of the right edge, `x + w`.
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// The vertical coordinate of the bottom edge, `y + h`.
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Tests a point against the rectangle, including the top and left edges
    /// and excluding the bottom and right edges. Empty rectangles contain no points.
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }

    /// Returns the overlap when it has positive area.
    ///
    /// Returns `None` for disjoint rectangles, touching edges or any nonfinite edge.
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

    /// Moves each edge inward by `by` points. Negative values expand the rectangle.
    /// Each dimension stops shrinking at zero, keeping its centre fixed.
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

    /// Offsets the origin by `(dx, dy)` points and keeps the same size.
    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// Linearly interpolates position and size from `self` at zero to `other`
    /// at one. Values of `t` outside that interval extrapolate.
    pub fn lerp(&self, other: Rect, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            mix(self.x, other.x),
            mix(self.y, other.y),
            mix(self.w, other.w),
            mix(self.h, other.h),
        )
    }

    /// Returns the origin and size in the order `[x, y, w, h]`.
    pub fn components(&self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }

    /// Returns `(x, w)` for the horizontal axis or `(y, h)` for the vertical axis.
    pub fn span(&self, axis: Axis) -> (f32, f32) {
        match axis {
            Axis::Horizontal => (self.x, self.w),
            Axis::Vertical => (self.y, self.h),
        }
    }

    /// Replaces the start and length along `axis` and preserves the other axis.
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

/// A direction along one axis of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Toward smaller x coordinates.
    Left,
    /// Toward larger x coordinates.
    Right,
    /// Toward smaller y coordinates.
    Up,
    /// Toward larger y coordinates.
    Down,
}

impl Direction {
    /// All four directions in left, right, up, down order.
    pub const ALL: [Direction; 4] = [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ];

    /// The axis along which the coordinate changes.
    pub fn axis(self) -> Axis {
        match self {
            Direction::Left | Direction::Right => Axis::Horizontal,
            Direction::Up | Direction::Down => Axis::Vertical,
        }
    }

    /// Returns true for right and down, the directions of increasing coordinates.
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
