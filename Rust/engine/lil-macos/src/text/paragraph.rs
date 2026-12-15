//! Wrapped, left-aligned system text in window points.

use std::ops::Range;
use std::ptr::null_mut;
use std::sync::Arc;

use lil_scene::Rect;

use super::{Font, Owned, Ref, attributed, own, shape};

/// A wrapped line. Draw its slice of [`Paragraph::text`] with
/// [`Scene::text`](lil_scene::Scene::text) and left alignment.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLine {
    /// The full line box in points from the paragraph's top left. Its width
    /// is the wrapping width, including unused space after the text.
    pub bounds: Rect,
    /// UTF-8 byte range in [`Paragraph::text`], excluding hard line breaks.
    /// A blank line has an empty range.
    pub bytes: Range<usize>,
}

/// An immutable layout of left-aligned system text at one width. Use the
/// same snapshot for drawing, hit testing and highlights. Reflowing at a new
/// width can move words even when the line count stays the same.
#[derive(Clone, Debug)]
pub struct Paragraph {
    text: Arc<str>,
    lines: Arc<[ParagraphLine]>,
    size: f32,
    bold: bool,
}

// Preserve explicit empty lines, including a final break. Separating them
// prevents Core Text from consuming multiple breaks at very narrow widths.
struct SourceLine {
    bytes: Range<usize>,
    typesetter: Option<Owned>,
}

/// Text and font prepared by [`Paragraph::prepare`] for repeated layout at
/// different widths. Keep this object on the layout thread. Its snapshots
/// can outlive it and move across threads.
pub struct PreparedParagraph {
    text: Arc<str>,
    source: Vec<SourceLine>,
    size: f32,
    bold: bool,
    line_height: f32,
    latest: Option<(f32, Paragraph)>,
}

impl Paragraph {
    /// Wrap once at `width` using the system font at `size`. Each line gets
    /// exactly `line_height` points. Use [`Self::prepare`] for repeated resizes.
    ///
    /// All dimensions are in points. Returns `None` if any dimension is
    /// nonpositive or nonfinite, or if Core Text cannot lay out the text.
    pub fn new(text: &str, width: f32, size: f32, bold: bool, line_height: f32) -> Option<Self> {
        if !width.is_finite() || width <= 0. {
            return None;
        }
        Self::prepare(text, size, bold, line_height)?.wrap(width)
    }

    /// Prepare the text for wrapping. Supply the system font size and line
    /// height in points. Prepare again when the text or style changes.
    ///
    /// Returns `None` if either dimension is nonpositive or nonfinite, or
    /// if Core Text cannot prepare the text.
    ///
    /// ```
    /// use lil_macos::Paragraph;
    /// let mut note = Paragraph::prepare("Read this sentence again.", 16., false, 22.).unwrap();
    /// let height = note.measure(100.).unwrap();
    /// let narrow = note.layout(100.).unwrap();
    /// let wide = note.layout(400.).unwrap();
    /// assert_eq!(height, narrow.height());
    /// assert!(height > wide.height());
    /// assert_eq!(narrow.text(), wide.text());
    /// ```
    pub fn prepare(
        text: &str,
        size: f32,
        bold: bool,
        line_height: f32,
    ) -> Option<PreparedParagraph> {
        if [size, line_height]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let mut source = Vec::new();
        let mut start = 0;
        loop {
            let rest = &text[start..];
            let count = rest
                .find(['\r', '\n', '\u{2028}', '\u{2029}'])
                .unwrap_or(rest.len());
            let end = start + count;
            let typesetter = if start == end {
                None
            } else {
                let string = attributed(&text[start..end], size.into(), Font::System(bold))?;
                // SAFETY: The attributed string is live during creation. The
                // returned immutable typesetter owns its layout input.
                Some(unsafe { own(CTTypesetterCreateWithAttributedString(string.0))? })
            };
            source.push(SourceLine {
                bytes: start..end,
                typesetter,
            });
            let tail = &text[end..];
            let Some(ch) = tail.chars().next() else { break };
            start = end
                + if tail.starts_with("\r\n") {
                    2
                } else {
                    ch.len_utf8()
                };
        }
        Some(PreparedParagraph {
            text: text.into(),
            source,
            size,
            bold,
            line_height,
            latest: None,
        })
    }

    /// Lines in top-to-bottom order. Empty text produces one blank line.
    /// A trailing hard line break adds a final blank line.
    pub fn lines(&self) -> &[ParagraphLine] {
        &self.lines
    }

    /// The original UTF-8 text, including hard line breaks. Wrapping leaves
    /// this string unchanged.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Total height in points, including the full height of each blank line.
    pub fn height(&self) -> f32 {
        self.lines.last().map_or(0., |line| line.bounds.bottom())
    }

    /// Find the nearest insertion point as a UTF-8 byte offset in [`Self::text`].
    /// Coordinates are in points from the paragraph's top left. A blank line
    /// returns its starting offset. Returns `None` outside the line boxes,
    /// including their right edge and the paragraph's bottom edge, or if
    /// Core Text cannot resolve the position.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let line = self.lines.iter().find(|line| line.bounds.contains(x, y))?;
        let text = &self.text[line.bytes.clone()];
        if text.is_empty() {
            return Some(line.bytes.start);
        }
        // Shape the same substring as the scene's single-line renderer.
        let shaped = shape(text, self.size.into(), Font::System(self.bold))?;
        let point = Point { x: x.into(), y: 0. };
        // SAFETY: The line is live and the position is relative to its baseline.
        let index = unsafe { CTLineGetStringIndexForPosition(shaped.0, point) };
        Some(line.bytes.start + byte_offset(text, index)?)
    }

    /// Return up to one highlight rectangle per line in paragraph-relative
    /// points. Each rectangle spans the primary caret positions at the ends
    /// of the selected text and is clipped to that line's box.
    ///
    /// An empty range or one covering only hard breaks yields no rectangles.
    /// The same holds for a range outside the text or one that splits a
    /// UTF-8 character.
    pub fn range_bounds(&self, bytes: Range<usize>) -> Vec<Rect> {
        if self.text.get(bytes.clone()).is_none() {
            return Vec::new();
        }
        self.lines
            .iter()
            .filter_map(|line| {
                let start = bytes.start.max(line.bytes.start);
                let end = bytes.end.min(line.bytes.end);
                if start >= end {
                    return None;
                }
                let shaped = shape(
                    &self.text[line.bytes.clone()],
                    self.size.into(),
                    Font::System(self.bold),
                )?;
                let offset = |byte| {
                    let index = self.text[line.bytes.start..byte].encode_utf16().count() as isize;
                    // SAFETY: index is a UTF-16 boundary in the line. The secondary caret is optional.
                    unsafe { CTLineGetOffsetForStringIndex(shaped.0, index, null_mut()) as f32 }
                };
                let (a, b) = (offset(start), offset(end));
                let bounds = Rect::new(a.min(b), line.bounds.y, (b - a).abs(), line.bounds.h);
                line.bounds.intersection(bounds)
            })
            .collect()
    }
}

impl PreparedParagraph {
    /// Measure height at the given width, both in points. A subsequent
    /// [`Self::layout`] at the same width reuses all lines. Returns `None`
    /// for a nonpositive or nonfinite width or if wrapping fails.
    pub fn measure(&mut self, width: f32) -> Option<f32> {
        Some(self.at_width(width)?.height())
    }

    /// Wrap at `width` points and return an immutable snapshot. Only the
    /// latest successful layout is cached. Earlier snapshots remain usable.
    /// Returns `None` for a nonpositive or nonfinite width or if wrapping fails.
    pub fn layout(&mut self, width: f32) -> Option<Paragraph> {
        self.at_width(width).cloned()
    }

    fn at_width(&mut self, width: f32) -> Option<&Paragraph> {
        if !width.is_finite() || width <= 0. {
            return None;
        }
        if self.latest.as_ref().is_none_or(|(w, _)| *w != width) {
            self.latest = Some((width, self.wrap(width)?));
        }
        self.latest.as_ref().map(|(_, paragraph)| paragraph)
    }

    fn wrap(&self, width: f32) -> Option<Paragraph> {
        let mut lines = Vec::with_capacity(self.source.len());
        let mut push = |bytes| {
            let y = lines.len() as f32 * self.line_height;
            lines.push(ParagraphLine {
                bounds: Rect::new(0., y, width, self.line_height),
                bytes,
            });
        };
        for line in &self.source {
            let Some(typesetter) = &line.typesetter else {
                push(line.bytes.clone());
                continue;
            };
            let mut start = line.bytes.start;
            let mut index = 0;
            while start < line.bytes.end {
                // SAFETY: index is the previous break in this live typesetter's
                // UTF-16 input. Each new width starts at index zero.
                let units =
                    unsafe { CTTypesetterSuggestLineBreak(typesetter.0, index, width.into()) };
                let len = byte_offset(&self.text[start..line.bytes.end], units)?;
                if len == 0 {
                    return None;
                }
                push(start..start + len);
                start += len;
                index += units;
            }
        }
        Some(Paragraph {
            text: Arc::clone(&self.text),
            lines: lines.into(),
            size: self.size,
            bold: self.bold,
        })
    }
}

/// Core Text counts UTF-16 code units. Rust slices are indexed in UTF-8 bytes.
fn byte_offset(text: &str, units: isize) -> Option<usize> {
    let mut left = usize::try_from(units).ok()?;
    let mut bytes = 0;
    while left > 0 {
        let ch = text[bytes..].chars().next()?;
        left = left.checked_sub(ch.len_utf16())?;
        bytes += ch.len_utf8();
    }
    Some(bytes)
}

#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTTypesetterCreateWithAttributedString(string: Ref) -> Ref;
    fn CTTypesetterSuggestLineBreak(typesetter: Ref, start: isize, width: f64) -> isize;
    fn CTLineGetStringIndexForPosition(line: Ref, position: Point) -> isize;
    fn CTLineGetOffsetForStringIndex(line: Ref, index: isize, secondary_offset: *mut f64) -> f64;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_width_is_retained_until_the_next_successful_reflow() {
        let mut prepared = Paragraph::prepare("read\n\nnext", 16., false, 22.).unwrap();
        assert_eq!(prepared.measure(120.), Some(66.));
        let snapshot = prepared.layout(120.).unwrap();
        let old = Arc::downgrade(&snapshot.lines);
        drop(snapshot);
        assert!(old.upgrade().is_some());
        let same = prepared.layout(120.).unwrap();
        assert!(Arc::ptr_eq(&same.lines, &old.upgrade().unwrap()));
        drop(same);
        prepared.measure(120.25).unwrap();
        assert!(old.upgrade().is_none());
    }
}
