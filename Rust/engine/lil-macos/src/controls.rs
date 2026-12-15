//! Mount AppKit controls above a Metal scene. All positions are in points.
//! Reuse the same nonzero ID on each update to preserve AppKit state.

use lil_scene::Rect;
use std::ffi::{CString, c_char};
use std::ptr::null;

/// Color of a flexible system button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// Standard bezel.
    Standard,
    /// System gray.
    Gray,
    /// System orange.
    Orange,
    /// User's accent color.
    Accent,
}

/// One native presentation. Consecutive segments with a common group
/// share one AppKit control but still send individual action IDs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind<'a> {
    /// System push button.
    Button,
    /// Accent-colored push button.
    Prominent,
    /// Image-only button using an SF Symbol and a spoken label.
    Symbol(&'a str),
    /// System switch aligned to the trailing edge of its slot.
    Switch,
    /// One member of a single-selection group.
    Segment(u32),
    /// A persistent search field with the model's committed text.
    Search(&'a str),
    /// A button that fills its bounds with a custom type size.
    Flexible {
        /// Size of the system font in points.
        size: f32,
        /// System bezel tint.
        tint: Tint,
    },
    /// Offer the command on a secondary click within its bounds.
    ContextItem {
        /// Stable owner ID. Replacing it retires old menu actions.
        owner: u32,
        /// Optional system image.
        symbol: Option<&'a str>,
    },
    /// Decorative glass surface. Put it before the controls it backs.
    Glass,
    /// Decorative symbol that uses the accent tint when selected.
    Image(&'a str),
}

/// All strings are borrowed only until [update] returns.
#[derive(Clone, Copy, Debug)]
pub struct Control<'a> {
    /// Stable identity or, for menu items, the target action ID.
    pub id: u32,
    /// Native presentation.
    pub kind: Kind<'a>,
    /// Slot in window content coordinates.
    pub bounds: Rect,
    /// Visible title or accessible name.
    pub label: &'a str,
    /// Whether AppKit accepts activation.
    pub enabled: bool,
    /// Switch value, selection or tint.
    pub selected: bool,
}

#[repr(C)]
struct Spec {
    kind: u32,
    id: u32,
    group: u32,
    flags: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    size: f32,
    label: *const c_char,
    symbol: *const c_char,
    value: *const c_char,
}
const _: () = assert!(size_of::<Spec>() == 64);

/// Synchronize the active window, dropping controls missing from this list.
/// A user gesture sends [crate::window::Input::ActivateControl] or
/// [crate::window::Input::Edit]. Updating from the model never invokes the action.
/// Off the main thread or outside a running window this has no effect.
pub fn update(controls: &[Control<'_>], focused: Option<u32>) {
    with_specs(controls, |specs| {
        // SAFETY: the spec buffers live until AppKit copies them and returns.
        unsafe { lil_window_controls(specs.as_ptr(), specs.len(), focused.unwrap_or(0)) }
    });
}

/// Draw AppKit views over a rendered Metal image on the main thread. This
/// uses an unordered window. Desktop backdrops and key-window focus effects
/// can differ from a live window. Supply a document to include its text view.
pub fn paint_preview(
    image: &mut crate::Image,
    scale: u32,
    dark: bool,
    controls: &[Control<'_>],
    document: Option<(Rect, &str)>,
) -> Result<(), String> {
    let bytes = (image.width as usize)
        .checked_mul(image.height as usize)
        .and_then(|n| n.checked_mul(4));
    if !matches!(scale, 1 | 2) || bytes != Some(image.pixels.len()) || image.pixels.is_empty() {
        return Err("invalid AppKit preview size or scale".into());
    }
    let mut frame = [0.; 4];
    let text = document.map(|(r, text)| {
        frame = [r.x, r.y, r.w, r.h];
        string(text)
    });
    let ok = with_specs(controls, |specs| {
        // SAFETY: the bitmap's length was checked above. All input buffers
        // remain valid until AppKit has finished drawing and released the context.
        unsafe {
            lil_preview_controls(
                specs.as_ptr(),
                specs.len(),
                image.pixels.as_mut_ptr(),
                image.width,
                image.height,
                scale,
                dark,
                frame.as_ptr(),
                text.as_ref().map_or(null(), |s| s.as_ptr()),
            )
        }
    });
    ok.then_some(())
        .ok_or_else(|| "cannot draw AppKit preview on this thread".into())
}

fn string(value: &str) -> CString {
    CString::new(value).unwrap_or_else(|_| CString::new(value.replace('\0', "�")).unwrap())
}

fn with_specs<T>(controls: &[Control<'_>], f: impl FnOnce(&[Spec]) -> T) -> T {
    let mut strings = Vec::with_capacity(controls.len());
    let mut store = |value: &str| {
        let s = string(value);
        let p = s.as_ptr();
        strings.push(s);
        p
    };
    let specs: Vec<_> = controls
        .iter()
        .map(|c| {
            let mut flags = u32::from(c.enabled) | (u32::from(c.selected) << 1);
            let (mut group, mut size, mut symbol, mut value) = (0, 0., null(), null());
            let kind = match c.kind {
                Kind::Button => 1,
                Kind::Prominent => 2,
                Kind::Symbol(s) => {
                    symbol = store(s);
                    3
                }
                Kind::Switch => 4,
                Kind::Segment(g) => {
                    group = g;
                    5
                }
                Kind::Search(s) => {
                    value = store(s);
                    6
                }
                Kind::Flexible { size: points, tint } => {
                    size = if points.is_finite() {
                        points.clamp(1., 256.)
                    } else {
                        13.
                    };
                    flags |= match tint {
                        Tint::Standard => 0,
                        Tint::Gray => 4,
                        Tint::Orange => 8,
                        Tint::Accent => 16,
                    };
                    7
                }
                Kind::ContextItem {
                    owner,
                    symbol: icon,
                } => {
                    group = owner;
                    symbol = icon.map_or(null(), &mut store);
                    8
                }
                Kind::Glass => 9,
                Kind::Image(s) => {
                    symbol = store(s);
                    10
                }
            };
            let Rect { x, y, w, h } = c.bounds;
            Spec {
                kind,
                id: c.id,
                group,
                flags,
                x,
                y,
                w,
                h,
                size,
                label: store(c.label),
                symbol,
                value,
            }
        })
        .collect();
    f(&specs)
}

unsafe extern "C" {
    fn lil_window_controls(specs: *const Spec, count: usize, focused: u32);
    fn lil_preview_controls(
        specs: *const Spec,
        count: usize,
        pixels: *mut u8,
        width: u32,
        height: u32,
        scale: u32,
        dark: bool,
        frame: *const f32,
        document: *const c_char,
    ) -> bool;
}
