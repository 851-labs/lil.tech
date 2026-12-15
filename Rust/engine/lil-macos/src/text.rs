//! Shape at the requested point size, then draw at the display's backing scale.
//! Keeping the two separate preserves the system font's optical sizing.

pub(super) mod paragraph;
pub(super) mod truncate;

use std::ffi::c_void;
use std::ptr::{null, null_mut};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Font {
    System(bool),
    Monospace(bool),
}

/// A tightly packed, top-down R8 mask. All measurements are in backing pixels.
pub(super) struct Mask {
    pub(super) pixels: Vec<u8>,
    /// Color-font runs only, in premultiplied RGBA8 at the same origin.
    pub(super) color: Option<Vec<u8>>,
    pub(super) width: u32,
    pub(super) height: u32,
    /// The typographic width, including spaces. Subtract half to center the line.
    pub(super) advance: f32,
    /// Offset from the typographic left edge to the first column of the mask.
    pub(super) left: f32,
    /// Offset from the vertical center of the line to the first row of the mask.
    pub(super) top: f32,
}

/// Returns None for an empty line, invalid dimensions or a failed native allocation.
pub(super) fn rasterize(text: &str, size: f32, font: Font, scale: f32) -> Option<Mask> {
    const MAX_SIDE: f64 = 16_384.0;
    let size = f64::from(size);
    let scale = f64::from(scale);
    if text.is_empty() || !(size > 0.0 && scale > 0.0 && size * scale <= MAX_SIDE) {
        return None;
    }

    let line = shape(text, size, font)?;
    let (mut ascent, mut descent) = (0.0, 0.0);
    // SAFETY: The line stays alive through both calls. A null graphics context
    // asks for the ink bounds relative to the baseline origin.
    let (advance, ink) = unsafe {
        let advance = CTLineGetTypographicBounds(line.0, &mut ascent, &mut descent, null_mut());
        (advance * scale, CTLineGetImageBounds(line.0, null()))
    };
    if ink.width <= 0.0 || ink.height <= 0.0 {
        return None;
    }

    // The ink can extend past any edge of the typographic box. Round outwards
    // and leave room for antialiasing and a transparent texel around the ink.
    let left = (ink.x * scale).floor() - 2.0;
    let bottom = (ink.y * scale).floor() - 2.0;
    let right = ((ink.x + ink.width) * scale).ceil() + 2.0;
    let top = ((ink.y + ink.height) * scale).ceil() + 2.0;
    let (width, height) = (right - left, top - bottom);
    if !(1.0..=MAX_SIDE).contains(&width) || !(1.0..=MAX_SIDE).contains(&height) {
        return None;
    }
    let (width, height) = (width as usize, height as usize);
    let mut pixels = vec![0; width * height];

    let mut color = None;
    // SAFETY: Both contexts borrow their exact row strides until released.
    // The line owns its runs, their attributes and the fallback fonts.
    unsafe {
        let bitmap = |data: *mut u8, stride, space, info| {
            let cg = own(CGBitmapContextCreate(
                data.cast(),
                width,
                height,
                8,
                stride,
                space,
                info,
            ))?;
            CGContextSetShouldAntialias(cg.0, true);
            CGContextSetShouldSmoothFonts(cg.0, false);
            // Quartz uses an upwards y axis, but stores the top row first.
            CGContextScaleCTM(cg.0, scale, scale);
            Some(cg)
        };
        let mask = bitmap(pixels.as_mut_ptr(), width, null(), ALPHA_ONLY)?;
        let runs = || {
            let array = CTLineGetGlyphRuns(line.0);
            (0..CFArrayGetCount(array)).map(move |i| CFArrayGetValueAtIndex(array, i))
        };
        let is_color = |run| {
            let font = CFDictionaryGetValue(CTRunGetAttributes(run), kCTFontAttributeName);
            !font.is_null() && CTFontGetSymbolicTraits(font) & COLOR_GLYPHS != 0
        };
        let (x, y) = (-left / scale, -bottom / scale);
        if text.is_ascii() || !runs().any(is_color) {
            CGContextSetTextPosition(mask.0, x, y);
            CTLineDraw(line.0, mask.0);
        } else {
            // Preserve the original shaped positions, including bidi, fallback
            // and joined sequences. Only color runs need an RGB context.
            let space = own(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
            let rgba = color.insert(vec![0; width * height * 4]);
            let rgb = bitmap(rgba.as_mut_ptr(), width * 4, space.0, PREMULTIPLIED_LAST)?;
            for run in runs() {
                let target = if is_color(run) { rgb.0 } else { mask.0 };
                CGContextSetTextPosition(target, x, y);
                CTRunDraw(run, target, Range { start: 0, len: 0 });
            }
        }
    }

    Some(Mask {
        pixels,
        color,
        width: width as u32,
        height: height as u32,
        advance: advance as f32,
        left: left as f32,
        top: ((ascent - descent) * scale * 0.5 - top) as f32,
    })
}

fn shape(text: &str, size: f64, font: Font) -> Option<Owned> {
    let attributed = attributed(text, size, font)?;
    // SAFETY: The attributed string stays alive through creation. The line retains its runs.
    unsafe { own(CTLineCreateWithAttributedString(attributed.0)) }
}

fn attributed(text: &str, size: f64, font: Font) -> Option<Owned> {
    // SAFETY: Core Foundation copies the supplied UTF-8 bytes. The attribute
    // range uses the resulting string's UTF-16 length.
    unsafe {
        let string = own(CFStringCreateWithBytes(
            null(),
            text.as_ptr(),
            text.len() as isize,
            UTF8,
            0,
        ))?;
        let font = own(match font {
            Font::System(bold) => {
                let style = if bold { EMPHASIZED_SYSTEM } else { SYSTEM };
                CTFontCreateUIFontForLanguage(style, size, null())
            }
            Font::Monospace(bold) => lil_create_monospace_font(size, bold),
        })?;
        let attributed = own(CFAttributedStringCreateMutable(null(), 0))?;
        CFAttributedStringReplaceString(attributed.0, Range { start: 0, len: 0 }, string.0);
        let all = Range {
            start: 0,
            len: CFStringGetLength(string.0),
        };
        CFAttributedStringSetAttribute(attributed.0, all, kCTFontAttributeName, font.0);
        Some(attributed)
    }
}

type Ref = *const c_void;

struct Owned(Ref);

/// Takes one create-rule reference, including CGContextRef.
unsafe fn own(object: Ref) -> Option<Owned> {
    (!object.is_null()).then(|| Owned(object))
}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: Each non-null create-rule reference is released exactly once.
        unsafe { CFRelease(self.0) }
    }
}

#[repr(C)]
struct Range {
    start: isize,
    len: isize,
}

#[repr(C)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
const SYSTEM: u32 = 2; // kCTFontUIFontSystem
const EMPHASIZED_SYSTEM: u32 = 3; // kCTFontUIFontEmphasizedSystem
const ALPHA_ONLY: u32 = 7; // kCGImageAlphaOnly
const PREMULTIPLIED_LAST: u32 = 1; // kCGImageAlphaPremultipliedLast
const COLOR_GLYPHS: u32 = 1 << 13; // kCTFontTraitColorGlyphs

unsafe extern "C" {
    fn lil_create_monospace_font(size: f64, bold: bool) -> Ref;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: Ref);
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
    fn CFDictionaryGetValue(dictionary: Ref, key: Ref) -> Ref;
    fn CFStringCreateWithBytes(
        alloc: Ref,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: u8,
    ) -> Ref;
    fn CFStringGetLength(string: Ref) -> isize;
    fn CFAttributedStringCreateMutable(alloc: Ref, max_len: isize) -> Ref;
    fn CFAttributedStringReplaceString(string: Ref, range: Range, replacement: Ref);
    fn CFAttributedStringSetAttribute(string: Ref, range: Range, key: Ref, value: Ref);
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontAttributeName: Ref;
    fn CTFontCreateUIFontForLanguage(style: u32, size: f64, language: Ref) -> Ref;
    fn CTLineCreateWithAttributedString(string: Ref) -> Ref;
    fn CTLineGetTypographicBounds(
        line: Ref,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
    fn CTLineGetImageBounds(line: Ref, context: Ref) -> Rect;
    fn CTLineDraw(line: Ref, context: Ref);
    fn CTLineGetGlyphRuns(line: Ref) -> Ref;
    fn CTRunGetAttributes(run: Ref) -> Ref;
    fn CTFontGetSymbolicTraits(font: Ref) -> u32;
    fn CTRunDraw(run: Ref, context: Ref, glyphs: Range);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Ref;
    fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        stride: usize,
        space: Ref,
        info: u32,
    ) -> Ref;
    fn CGContextSetShouldAntialias(context: Ref, enabled: bool);
    fn CGContextSetShouldSmoothFonts(context: Ref, enabled: bool);
    fn CGContextScaleCTM(context: Ref, x: f64, y: f64);
    fn CGContextSetTextPosition(context: Ref, x: f64, y: f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGULAR: Font = Font::System(false);
    const MONOSPACE: Font = Font::Monospace(false);

    #[test]
    fn code_columns_align_at_each_backing_scale() {
        for scale in [1., 2.] {
            let width = |text, font| rasterize(text, 14., font, scale).unwrap().advance;
            assert!(width("iiii", REGULAR) < width("WWWW", REGULAR));
            assert_eq!(width("iiii", MONOSPACE), width("WWWW", MONOSPACE));
            assert_eq!(width("fn()", MONOSPACE), width("   x", MONOSPACE));
        }
    }

    #[test]
    fn no_mask_for_blank_lines_or_invalid_sizes() {
        for text in ["", "   ", "\u{200b}"] {
            assert!(rasterize(text, 13.0, REGULAR, 1.0).is_none());
        }
        for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(rasterize("X", invalid, REGULAR, 1.0).is_none());
            assert!(rasterize("X", 13.0, REGULAR, invalid).is_none());
        }
    }

    #[test]
    fn backing_scale_preserves_point_metrics() {
        let base = rasterize("Tab 12", 13.0, REGULAR, 1.0).unwrap();
        for scale in [1.5, 2.0] {
            let scaled = rasterize("Tab 12", 13.0, REGULAR, scale).unwrap();
            assert!((base.advance - scaled.advance / scale).abs() < 0.01);
            assert!((base.left - scaled.left / scale).abs() < 2.0);
            assert!((base.top - scaled.top / scale).abs() < 2.0);
            assert!(scaled.width > base.width && scaled.height > base.height);
        }
    }

    #[test]
    fn mask_is_upright_and_descenders_extend_below_the_baseline() {
        let cap = rasterize("L", 32.0, REGULAR, 2.0).unwrap();
        let descender = rasterize("p", 32.0, REGULAR, 2.0).unwrap();
        let (upper, lower) = cap.pixels.split_at(cap.pixels.len() / 2);
        let sum = |pixels: &[u8]| pixels.iter().map(|&a| u64::from(a)).sum::<u64>();
        assert!(sum(lower) > sum(upper));
        assert!(descender.top + descender.height as f32 > cap.top + cap.height as f32);
    }

    #[test]
    fn overhangs_and_fallback_glyphs_have_a_clear_border() {
        for text in ["j", "A\u{0308}\u{0303}gy", "∫", "日本語", "مرحبا", "🎉"] {
            for font in [REGULAR, Font::System(true), MONOSPACE] {
                let mask = rasterize(text, 17.0, font, 2.0).unwrap();
                let (w, h) = (mask.width as usize, mask.height as usize);
                assert_eq!(mask.pixels.len(), w * h);
                let pixels = if let Some(color) = mask.color {
                    color
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|rgba| rgba[3])
                        .collect()
                } else {
                    mask.pixels
                };
                assert!(pixels.iter().any(|&a| a > 0), "{text}");
                for (y, row) in pixels.chunks_exact(w).enumerate() {
                    assert_eq!((row[0], row[w - 1]), (0, 0), "{text}");
                    if y == 0 || y == h - 1 {
                        assert!(row.iter().all(|&a| a == 0), "{text}");
                    }
                }
            }
        }
    }

    #[test]
    fn rasterization_is_repeatable_and_uses_the_requested_weight() {
        let render = |bold| {
            rasterize("Pane 2", 14.0, Font::System(bold), 2.0)
                .unwrap()
                .pixels
        };
        let regular = render(false);
        assert_ne!(regular, render(true));
        assert_eq!(regular, render(false));
    }
}
