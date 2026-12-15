//! Wrapped, left-aligned system text in window points.

use std::ops::Range;
use std::ptr::null_mut;
use std::sync::Arc;

use lil_scene::Rect;

use super::{Owned, Ref, attributed, own, shape};

/// Draw the indicated byte range with `Scene::text` and left alignment.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLine {
    /// Relative to the paragraph's top left. Includes space to the right of the text.
    pub bounds: Rect,
    /// UTF-8 offsets into `Paragraph::text`, excluding hard line breaks.
    pub bytes: Range<usize>,
}

/// An immutable snapshot. Reflowing at a new width produces new hit targets
/// even when the number of lines stays the same.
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

/// Text and font prepared once for a series of widths. Keep this object
/// on the layout thread. Its snapshots can outlive it and move across threads.
pub struct PreparedParagraph {
    text: Arc<str>,
    source: Vec<SourceLine>,
    size: f32,
    bold: bool,
    line_height: f32,
    latest: Option<(f32, Paragraph)>,
}

impl Paragraph {
    /// Wrap once at the supplied width. For a resizable view use [Self::prepare].
    pub fn new(text: &str, width: f32, size: f32, bold: bool, line_height: f32) -> Option<Self> {
        if !width.is_finite() || width <= 0. {
            return None;
        }
        Self::prepare(text, size, bold, line_height)?.wrap(width)
    }

    /// Prepare a typesetter for each nonempty hard line, preserving kerning
    /// and contextual shaping. Prepare again when the text or style changes.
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
                let string = attributed(&text[start..end], size.into(), bold)?;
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

    pub fn lines(&self) -> &[ParagraphLine] {
        &self.lines
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn height(&self) -> f32 {
        self.lines.last().map_or(0., |line| line.bounds.bottom())
    }

    /// Nearest insertion offset in UTF-8 bytes, or None outside the paragraph.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let line = self.lines.iter().find(|line| line.bounds.contains(x, y))?;
        let text = &self.text[line.bytes.clone()];
        if text.is_empty() {
            return Some(line.bytes.start);
        }
        // Shape the same substring as the scene's single-line renderer.
        let shaped = shape(text, self.size.into(), self.bold)?;
        let point = Point { x: x.into(), y: 0. };
        // SAFETY: The line is live and the position is relative to its baseline.
        let index = unsafe { CTLineGetStringIndexForPosition(shaped.0, point) };
        Some(line.bytes.start + byte_offset(text, index)?)
    }

    /// One clipped highlight per line, using the primary caret at each end.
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
                let shaped = shape(&self.text[line.bytes.clone()], self.size.into(), self.bold)?;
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
    /// Height in points. A subsequent layout at the same width reuses all lines.
    pub fn measure(&mut self, width: f32) -> Option<f32> {
        Some(self.at_width(width)?.height())
    }

    /// Return an immutable snapshot sharing its text and line storage. Only
    /// the latest width is cached here, regardless of the number of resizes.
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
