//! Arrange rectangles in window points. Pass a result to another layout to nest it.
//!
//! A toolbar can use a label measured by the caller and a flexible spacer.
//!
//! ```
//! use lil_arrange::{column, row, Grid, Rect, Track::*};
//! let window = Rect::new(0., 0., 320., 480.);
//! let [bar, body] = column(window, 8., [Fixed(40.), Weight(1.)]);
//! let [title, _, close] = row(bar, 4., [Content(85.5), Weight(1.), Fixed(40.)]);
//! assert_eq!(title.w, 85.5);
//! assert_eq!(close.right(), window.right());
//!
//! let keypad = Grid::uniform(body, 4, 5, 8.);
//! let zero = keypad.span(0, 4, 2, 1).unwrap();
//! let decimal = keypad.cell(2, 4).unwrap();
//! assert_eq!(zero.right() + 8., decimal.x);
//! ```
//!
//! Fixed tracks take priority, then measured content, then gaps and weights.
//! When a group cannot fit, its members shrink in proportion. Each positive
//! weight reserves a share alongside the gaps so tiny layouts still have
//! room for controls. Without weights, unused space stays at the trailing edge.
//! Negative lengths and non-finite inputs count as zero.

#![forbid(unsafe_code)]

pub mod list;

pub use lil_geometry::Rect;
pub use list::VirtualList;
use std::ops::Range;

/// A column width or row height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// Reserve this many points first.
    Fixed(f32),
    /// The preferred extent in points, measured by the caller.
    Content(f32),
    /// Divide the remaining space in proportion to the positive weights.
    Weight(f32),
}

/// Lay out children from left to right, filling the height of the parent.
pub fn row<const N: usize>(bounds: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    let (x, y) = axes(bounds);
    let mut next = distribute(x, gap, &tracks);
    tracks.map(|track| rect(next(track), y.clone()))
}

/// Lay out children from top to bottom, filling the width of the parent.
pub fn column<const N: usize>(bounds: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    let (x, y) = axes(bounds);
    let mut next = distribute(y, gap, &tracks);
    tracks.map(|track| rect(x.clone(), next(track)))
}

/// A set of column and row boundaries. Cells are queried by column, then row.
///
/// ```
/// use lil_arrange::{Grid, Rect, Track::*};
/// let form = Grid::new(Rect::new(10., 20., 300., 96.),
///     &[Content(90.), Weight(1.)], &[Fixed(28.); 3], 10., 6.);
/// assert_eq!(form.cell(1, 0), Some(Rect::new(110., 20., 200., 28.)));
/// assert_eq!(form.span(0, 2, 2, 1).unwrap().w, 300.);
/// ```
#[derive(Clone, Debug)]
pub struct Grid {
    columns: Tracks,
    rows: Tracks,
}

impl Grid {
    /// Give each column the same width and each row the same height.
    /// The gap shrinks equally in both directions. This allocates no cells.
    pub fn uniform(bounds: Rect, columns: usize, rows: usize, gap: f32) -> Self {
        let (x, y) = axes(bounds);
        let mut gap = points(gap);
        for (axis, n) in [(&x, columns), (&y, rows)] {
            if n > 1 {
                gap = gap.min((axis.end - axis.start) / (2. * n as f64 - 1.));
            }
        }
        Self {
            columns: Tracks::Even(x, columns, gap),
            rows: Tracks::Even(y, rows, gap),
        }
    }

    /// Size columns and rows independently. Space is proportional to their sum.
    pub fn new(
        bounds: Rect,
        columns: &[Track],
        rows: &[Track],
        column_gap: f32,
        row_gap: f32,
    ) -> Self {
        let (x, y) = axes(bounds);
        let fit = |axis, gap, tracks: &[Track]| {
            Tracks::Mixed(
                tracks
                    .iter()
                    .copied()
                    .map(distribute(axis, gap, tracks))
                    .collect(),
            )
        };
        Self {
            columns: fit(x, column_gap, columns),
            rows: fit(y, row_gap, rows),
        }
    }

    /// Return a zero-based cell, or `None` outside the grid.
    pub fn cell(&self, column: usize, row: usize) -> Option<Rect> {
        self.span(column, row, 1, 1)
    }

    /// Include the gaps between the covered tracks. Empty and out-of-range
    /// spans return `None`. The caller chooses which cells to occupy.
    pub fn span(&self, column: usize, row: usize, columns: usize, rows: usize) -> Option<Rect> {
        Some(rect(
            self.columns.span(column, columns)?,
            self.rows.span(row, rows)?,
        ))
    }
}

#[derive(Clone, Debug)]
enum Tracks {
    Even(Range<f64>, usize, f64),
    Mixed(Vec<Range<f64>>),
}

impl Tracks {
    fn span(&self, first: usize, count: usize) -> Option<Range<f64>> {
        let last = first.checked_add(count.checked_sub(1)?)?;
        match self {
            Self::Mixed(edges) => Some(edges.get(first)?.start..edges.get(last)?.end),
            Self::Even(axis, n, gap) => {
                if last >= *n {
                    return None;
                }
                let pitch = (axis.end - axis.start + gap) / *n as f64;
                let edge = |index: usize| axis.start + index as f64 * pitch;
                let end = if last + 1 == *n {
                    axis.end
                } else {
                    edge(last + 1) - gap
                };
                Some(edge(first).min(axis.end)..end.min(axis.end))
            }
        }
    }
}

fn points(n: f32) -> f64 {
    if n.is_finite() {
        f64::from(n.max(0.))
    } else {
        0.
    }
}

fn axes(bounds: Rect) -> (Range<f64>, Range<f64>) {
    let interval = |start: f32, size| {
        let start = if start.is_finite() {
            f64::from(start)
        } else {
            0.
        };
        start..(start + points(size)).min(f64::from(f32::MAX))
    };
    (interval(bounds.x, bounds.w), interval(bounds.y, bounds.h))
}

fn rect(x: Range<f64>, y: Range<f64>) -> Rect {
    // Convert shared edges just once. An extent rounded up across the origin
    // can otherwise let x + width reach into the following track.
    let extent = |a: Range<f64>| {
        let (start, end) = (a.start as f32, a.end as f32);
        // Preserve an exact extent when subtracting rounded endpoints would
        // change it. Moving the viewport must not change its row count.
        let requested = (a.end - a.start).max(0.) as f32;
        if start + requested == end {
            return requested;
        }
        let len = (end - start).max(0.);
        if start + len > end {
            len.next_down()
        } else {
            len
        }
    };
    Rect::new(x.start as f32, y.start as f32, extent(x), extent(y))
}

// Accumulate in double precision so fractional tracks do not drift apart
// and adding two large finite weights cannot overflow.
fn distribute(axis: Range<f64>, gap: f32, tracks: &[Track]) -> impl FnMut(Track) -> Range<f64> {
    let (mut fixed, mut content, mut weight) = (0., 0., 0.);
    let mut flexible = 0;
    for &track in tracks {
        match track {
            Track::Fixed(n) => fixed += points(n),
            Track::Content(n) => content += points(n),
            Track::Weight(n) => {
                weight += points(n);
                flexible += usize::from(points(n) > 0.);
            }
        }
    }
    let mut left = axis.end - axis.start;
    let mut reserve = |wanted: f64| {
        let used = wanted.min(left);
        left -= used;
        if wanted > 0. { used / wanted } else { 0. }
    };
    let fixed_scale = reserve(fixed);
    let content_scale = reserve(content);
    let gaps = tracks.len().saturating_sub(1);
    let gap = points(gap).min(left / (gaps + flexible).max(1) as f64);
    let unit = if weight > 0. {
        (left - gap * gaps as f64) / weight
    } else {
        0.
    };
    let mut cursor = axis.start;
    move |track| {
        let length = match track {
            Track::Fixed(n) => points(n) * fixed_scale,
            Track::Content(n) => points(n) * content_scale,
            Track::Weight(n) => points(n) * unit,
        };
        let start = cursor.min(axis.end);
        let end = (start + length).min(axis.end);
        cursor = end + gap;
        start..end
    }
}
