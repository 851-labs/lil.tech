//! Single-line truncation in window points.

use super::{
    CFStringGetLength, CTLineCreateWithAttributedString, CTLineGetImageBounds,
    CTLineGetTypographicBounds, Font, Owned, Range, Ref, attributed, own, shape,
};
use std::ptr::{null, null_mut};

/// Fit text to a single line of the renderer's system font, in points.
///
/// Returns the original string if it fits. Otherwise a logical prefix ends
/// at a composed character boundary and is followed by an ellipsis. A hard
/// line break also hides the remaining content. If even the ellipsis cannot
/// fit, the result is empty. Invalid dimensions or failed layout return None.
///
/// ```
/// use lil_macos::truncate_line;
/// let line = truncate_line("September meeting notes", 90., 16., false).unwrap();
/// assert!(line.ends_with('…'));
/// assert_eq!(truncate_line("Notes", 90., 16., false).as_deref(), Some("Notes"));
/// ```
pub fn truncate_line(text: &str, width: f32, size: f32, bold: bool) -> Option<String> {
    fit(text, width, size, Font::System(bold))
}

pub(crate) fn fit(text: &str, width: f32, size: f32, font: Font) -> Option<String> {
    if !width.is_finite() || width < 0. || !(0. < size && size <= 16_384.) {
        return None;
    }
    if width == 0. || text.is_empty() {
        return Some(String::new());
    }
    let (width, size) = (f64::from(width), f64::from(size));
    // Core Text can analyze the entire input at typesetter creation. Grow
    // a prefix until at least one complete cluster lies beyond the cut.
    // The last cluster in each sample may continue in the next sample.
    let mut budget = 128;
    loop {
        let sample = &text[..text.floor_char_boundary(budget.min(text.len()))];
        let end = sample
            .find([
                '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
            ])
            .unwrap_or(sample.len());
        let source = &text[..end];
        let input = attributed(source, size, font)?;
        // SAFETY: The attributed string owns the borrowed CFString throughout
        // the operation. Both the string length and Core Text breaks use UTF-16.
        let (string, len, typesetter) = unsafe {
            let string = CFAttributedStringGetString(input.0);
            let len = CFStringGetLength(string);
            let typesetter = own(CTTypesetterCreateWithAttributedString(input.0))?;
            (string, len, typesetter)
        };
        let suggest = |space| {
            // SAFETY: Zero is the start of this live, nonempty attributed string.
            unsafe { CTTypesetterSuggestClusterBreak(typesetter.0, 0, space) }.clamp(0, len)
        };
        let cluster = |index| {
            // SAFETY: Only valid UTF-16 indices enter the native call.
            (0..len)
                .contains(&index)
                .then(|| unsafe { CFStringGetRangeOfComposedCharactersAtIndex(string, index) })
        };
        let visible = if len == 0 { 0 } else { suggest(width) };
        if end == sample.len() && end < text.len() && visible >= cluster(len - 1)?.start {
            budget *= 2;
            continue;
        }
        if end == text.len() && visible == len {
            // A typesetter may put one oversized cluster on a line by itself.
            // SAFETY: The attributed string stays alive during line creation.
            let line = unsafe { own(CTLineCreateWithAttributedString(input.0))? };
            if extent(&line) <= width {
                return Some(text.to_owned());
            }
        }

        let room = width - extent(&shape("…", size, font)?);
        if room < 0. {
            return Some(String::new());
        }
        let mut upper = if room == 0. || visible == 0 {
            0
        } else {
            suggest(room).min(visible)
        };
        if upper < len {
            upper = cluster(upper)?.start;
        }
        // Joining the ellipsis can change kerning and contextual glyphs.
        // Try Core Text's estimate first. If it overflows, bisect the range
        // of clusters instead of removing long runs of zero-width text one by one.
        let mut lower = 0;
        let mut trial = upper;
        let mut best = String::from("…");
        while lower < upper {
            let result = with_ellipsis(source, trial);
            if extent(&shape(&result, size, font)?) <= width {
                best = result;
                lower = trial;
            } else {
                upper = cluster(trial - 1)?.start;
            }
            if lower < upper {
                let mid = cluster(lower + (upper - lower) / 2)?;
                trial = mid.start + mid.len;
            }
        }
        return Some(best);
    }
}

// Convert a Core Text prefix length to UTF-8 without scanning the hidden tail.
fn with_ellipsis(source: &str, mut units: isize) -> String {
    let mut result: String = source
        .chars()
        .take_while(|ch| {
            units -= ch.len_utf16() as isize;
            units >= 0
        })
        .collect();
    result.push('…');
    result
}

// Overhanging ink can extend beyond the advance. Whitespace has an advance
// but no ink, in which case Core Text can return a null image rectangle.
fn extent(line: &Owned) -> f64 {
    // SAFETY: Both calls borrow the live line, omitting optional outputs and context.
    unsafe {
        let advance = CTLineGetTypographicBounds(line.0, null_mut(), null_mut(), null_mut());
        let ink = CTLineGetImageBounds(line.0, null());
        if ink.width > 0. {
            advance.max(ink.x + ink.width) - ink.x.min(0.)
        } else {
            advance
        }
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFAttributedStringGetString(input: Ref) -> Ref;
    fn CFStringGetRangeOfComposedCharactersAtIndex(string: Ref, index: isize) -> Range;
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTTypesetterCreateWithAttributedString(input: Ref) -> Ref;
    fn CTTypesetterSuggestClusterBreak(typesetter: Ref, start: isize, width: f64) -> isize;
}
