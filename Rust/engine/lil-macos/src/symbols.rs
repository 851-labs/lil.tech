//! SF Symbols from the installed macOS catalog.
//!
//! Use [lil_scene::Scene::symbol] for canvas content and
//! [crate::controls::Kind::Symbol] for an AppKit button.

use crate::text::Mask;
use lil_scene::SymbolWeight;
use std::ffi::{CString, c_char};

/// Whether this version of the OS provides a symbol by this name.
pub fn available(name: &str) -> bool {
    let Ok(name) = CString::new(name) else {
        return false;
    };
    // SAFETY: a null pixel pointer requests lookup only. The name lives through the call.
    unsafe { lil_symbol_mask(name.as_ptr(), 0, 0., std::ptr::null_mut(), 0) }
}

pub(crate) fn rasterize(name: &str, weight: SymbolWeight, points: f32, scale: f32) -> Option<Mask> {
    let name = CString::new(name).ok()?;
    let side = (points * scale).round() as u32;
    // Bound an individual allocation even for a huge, partially clipped request.
    if !(1..=1024).contains(&side) {
        return None;
    }
    let mut pixels = vec![0; (side * side) as usize];
    // SAFETY: the caller owns a zeroed side × side alpha bitmap and the
    // NUL-terminated name. AppKit finishes drawing before returning.
    unsafe {
        lil_symbol_mask(
            name.as_ptr(),
            weight as u8,
            points,
            pixels.as_mut_ptr(),
            side,
        )
    }
    .then_some(Mask {
        pixels,
        color: None,
        width: side,
        height: side,
        left: 0.,
        top: -(side as f32) * 0.5,
        advance: side as f32,
    })
}

unsafe extern "C" {
    fn lil_symbol_mask(
        name: *const c_char,
        weight: u8,
        points: f32,
        pixels: *mut u8,
        side: u32,
    ) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_resolves_a_real_glyph_at_different_weights_and_scales() {
        assert!(available("gearshape.fill"));
        assert!(!available("lil.nonexistent.symbol") && !available("star\0.fill"));
        assert!(rasterize("star", SymbolWeight::Regular, 5000., 2.).is_none());
        for scale in [1., 2.] {
            let light = rasterize("plus", SymbolWeight::Light, 24., scale).unwrap();
            let heavy = rasterize("plus", SymbolWeight::Heavy, 24., scale).unwrap();
            assert_eq!(light.width, (24. * scale) as u32);
            let ink = |m: &Mask| m.pixels.iter().map(|p| *p as u64).sum::<u64>();
            assert!(ink(&light) > 0 && ink(&light) < ink(&heavy));
        }
    }
}
