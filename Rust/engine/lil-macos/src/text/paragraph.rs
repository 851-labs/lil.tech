//! Wrapped, left-aligned system text in window points.

use std::ops::Range;
use std::ptr::null_mut;

use lil_scene::Rect;

use super::{Ref, attributed, own, shape};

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
    text: String,
    lines: Vec<ParagraphLine>,
    size: f32,
    bold: bool,
}

impl Paragraph {
    pub fn new(text: &str, width: f32, size: f32, bold: bool, line_height: f32) -> Option<Self> {
        if [width, size, line_height]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.0)
        {
            return None;
        }
        let mut lines = Vec::new();
        let mut push = |bytes| {
            let y = lines.len() as f32 * line_height;
            lines.push(ParagraphLine {
                bounds: Rect::new(0., y, width, line_height),
                bytes,
            });
        };

        // At tiny widths the typesetter can consume several newlines with
        // one glyph. Keep explicit empty lines and treat CRLF as one break.
        let mut start = 0;
        loop {
            let rest = &text[start..];
            let count = rest
                .find(['\r', '\n', '\u{2028}', '\u{2029}'])
                .unwrap_or(rest.len());
            let end = start + count;
            if start == end {
                push(start..start);
            } else {
                let string = attributed(&text[start..end], size.into(), bold)?;
                // SAFETY: The attributed string is live throughout typesetting.
                let typesetter = unsafe { own(CTTypesetterCreateWithAttributedString(string.0))? };
                let mut index = 0;
                while start < end {
                    // SAFETY: index follows the previous break in this UTF-16 string.
                    let units =
                        unsafe { CTTypesetterSuggestLineBreak(typesetter.0, index, width.into()) };
                    let len = byte_offset(&text[start..end], units)?;
                    if len == 0 {
                        return None;
                    }
                    push(start..start + len);
                    start += len;
                    index += units;
                }
            }
            let tail = &text[end..];
            let Some(ch) = tail.chars().next() else { break };
            start += if tail.starts_with("\r\n") {
                2
            } else {
                ch.len_utf8()
            };
        }
        Some(Self {
            text: text.to_owned(),
            lines,
            size,
            bold,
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
