//! Virtual scrolling for constant-height rows. Only the visible range needs
//! to be measured, drawn or read from the data source. Indices start at zero.
//!
//! ```
//! use lil_arrange::{Rect, VirtualList};
//! let viewport = Rect::new(8., 40., 200., 80.);
//! let mut list = VirtualList::new(viewport, 100_000, 20.);
//! list.scroll_by(30.5);
//! assert_eq!(list.visible(0), 1..6);
//! assert_eq!(list.visible(1), 0..7);
//! assert_eq!(list.hit_test(12., 40.), Some(1));
//! for index in list.visible(0) {
//!     let row = list.row(index).unwrap();
//!     assert!(viewport.intersection(row).is_some());
//! }
//! ```
//!
//! A keyboard selection can move directly to the end. A taller viewport
//! clamps the offset without leaving empty space below the final row.
//!
//! ```
//! use lil_arrange::{Rect, VirtualList};
//! let mut list = VirtualList::new(Rect::new(0., 0., 120., 50.), 100_000, 25.);
//! assert!(list.reveal(99_999));
//! assert_eq!(list.visible(0), 99_998..100_000);
//! list.resize(Rect::new(0., 0., 120., 100.));
//! assert_eq!(list.visible(0), 99_996..100_000);
//! list.set_count(2);
//! assert_eq!(list.offset(), 0.);
//! ```

use super::{Rect, axes, points, rect};
use std::ops::Range;

/// A viewport into a list. Storage and range calculations take constant space.
/// Double-precision offsets preserve subpoint deltas far down the list.
#[derive(Clone, Copy, Debug)]
pub struct VirtualList {
    viewport: Rect,
    count: usize,
    height: f64,
    offset: f64,
}

impl VirtualList {
    /// Start at the top. A non-positive or non-finite row height disables the list.
    pub fn new(viewport: Rect, count: usize, row_height: f32) -> Self {
        let (x, y) = axes(viewport);
        Self {
            viewport: rect(x, y),
            count,
            height: points(row_height),
            offset: 0.,
        }
    }

    /// Keep the current offset in points, clamped to the new viewport.
    pub fn resize(&mut self, viewport: Rect) {
        let (x, y) = axes(viewport);
        self.viewport = rect(x, y);
        self.set_offset(self.offset);
    }

    /// Update the data source length, clamping the offset if it shrank.
    pub fn set_count(&mut self, count: usize) {
        self.count = count;
        self.set_offset(self.offset);
    }

    /// Distance from the start of the first row to the viewport top, in points.
    pub fn offset(&self) -> f64 {
        self.offset
    }

    /// Largest offset that keeps the bottom of the list in the viewport.
    pub fn max_offset(&self) -> f64 {
        (self.count as f64 * self.height - f64::from(self.viewport.h)).max(0.)
    }

    /// Clamp to the scrollable range and report any change. Ignore non-finite inputs.
    pub fn set_offset(&mut self, offset: f64) -> bool {
        if !offset.is_finite() {
            return false;
        }
        let old = self.offset;
        self.offset = offset.clamp(0., self.max_offset());
        self.offset != old
    }

    /// Positive deltas move later rows into view. Return whether scrolling moved.
    pub fn scroll_by(&mut self, delta: f64) -> bool {
        self.set_offset(self.offset + delta)
    }

    /// Scroll just enough to show the whole row. A row taller than the
    /// viewport aligns at the top. Invalid indices leave the offset unchanged.
    pub fn reveal(&mut self, index: usize) -> bool {
        if index >= self.count || self.empty() {
            return false;
        }
        let top = index as f64 * self.height;
        let bottom = top + self.height - f64::from(self.viewport.h);
        self.set_offset(self.offset.clamp(bottom.min(top), top))
    }

    fn empty(&self) -> bool {
        self.count == 0 || self.height == 0. || self.viewport.w == 0. || self.viewport.h == 0.
    }

    /// Include partial rows and up to `overscan` neighbors on either side.
    /// A row touching only the bottom or top edge is outside the viewport.
    pub fn visible(&self, overscan: usize) -> Range<usize> {
        if self.empty() {
            return 0..0;
        }
        let first = (self.offset / self.height).floor() as usize;
        let end = ((self.offset + f64::from(self.viewport.h)) / self.height).ceil() as usize;
        first.saturating_sub(overscan)..end.saturating_add(overscan).min(self.count)
    }

    fn edge(&self, index: usize) -> f64 {
        let y = f64::from(self.viewport.y) + (index as f64 * self.height - self.offset);
        y.clamp(f64::from(f32::MIN), f64::from(f32::MAX))
    }

    /// The full rectangle of any valid row, including rows outside the viewport.
    /// Apply the viewport clip when drawing.
    pub fn row(&self, index: usize) -> Option<Rect> {
        if index >= self.count || self.height == 0. {
            return None;
        }
        let (x, _) = axes(self.viewport);
        Some(rect(x, self.edge(index)..self.edge(index + 1)))
    }

    /// Find the row under a point, ignoring overscan. A shared edge belongs
    /// to the following row, including when rounded into window coordinates.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        if self.empty() || !self.viewport.contains(x, y) {
            return None;
        }
        let offset = f64::from(y) - f64::from(self.viewport.y) + self.offset;
        let guess = (offset / self.height).floor() as usize;
        [guess, guess.saturating_add(1), guess.saturating_sub(1)]
            .into_iter()
            .find(|&i| self.row(i).is_some_and(|r| r.contains(x, y)))
    }
}
