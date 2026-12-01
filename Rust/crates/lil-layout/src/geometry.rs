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

    pub(crate) fn components(&self) -> [f32; 4] {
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

/// The line a split's panes are laid out along.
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
