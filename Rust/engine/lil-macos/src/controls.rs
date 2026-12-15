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

/// Presentation and behavior of a [Kind::MenuItem].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRole {
    /// A command with no state indicator.
    Action,
    /// A checkmark when [Control::selected] is true.
    Check,
    /// A horizontal line indicating a partial selection.
    Mixed,
    /// A dot when [Control::selected] is true.
    Radio,
    /// A noninteractive divider.
    Separator,
    /// A noninteractive section title.
    Header,
    /// A parent of the following deeper items.
    Submenu,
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
    /// A row in a context menu. List each submenu immediately before its
    /// children, using the same bounds and owner throughout the subtree.
    /// Use ID zero for separators, headers and submenus.
    MenuItem {
        /// Stable owner ID. Replacing it retires old menu actions.
        owner: u32,
        /// Zero at the top level. Each submenu adds one level.
        depth: u32,
        /// How AppKit presents the row.
        role: MenuRole,
        /// Optional system image.
        symbol: Option<&'a str>,
        /// Highlight a destructive command in the system red.
        destructive: bool,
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
    /// Switch value, menu checkmark, selection or tint.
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
    depth: u32,
    label: *const c_char,
    symbol: *const c_char,
    value: *const c_char,
    clip: [f32; 4],
}
const _: () = assert!(size_of::<Spec>() == 80);

/// Synchronize the active window, dropping controls missing from this list.
/// A user gesture sends [crate::window::Input::ActivateControl] or
/// [crate::window::Input::Edit]. Updating from the model never invokes the action.
/// Off the main thread or outside a running window this has no effect.
pub fn update(controls: &[Control<'_>], focused: Option<u32>) {
    update_clipped(controls, focused, |_| None);
}

/// Like [update], with each control's enclosing clip in window points.
/// Keep [Control::bounds] at the full layout size. Return the same clip
/// for each member of a segment group, or `None` for the window bounds.
pub fn update_clipped(
    controls: &[Control<'_>],
    focused: Option<u32>,
    clip: impl Fn(u32) -> Option<Rect>,
) {
    with_specs(controls, clip, |specs| {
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
    paint_preview_clipped(
        image,
        scale,
        dark,
        controls,
        document.map(|(rect, text)| (rect, text, rect)),
        |_| None,
    )
}

/// Like [paint_preview], using the same clips as [update_clipped]. The
/// optional document supplies its full frame, text and visible rectangle.
pub fn paint_preview_clipped(
    image: &mut crate::Image,
    scale: u32,
    dark: bool,
    controls: &[Control<'_>],
    document: Option<(Rect, &str, Rect)>,
    clip: impl Fn(u32) -> Option<Rect>,
) -> Result<(), String> {
    let bytes = (image.width as usize)
        .checked_mul(image.height as usize)
        .and_then(|n| n.checked_mul(4));
    if !matches!(scale, 1 | 2) || bytes != Some(image.pixels.len()) || image.pixels.is_empty() {
        return Err("invalid AppKit preview size or scale".into());
    }
    let mut frame = [0.; 8];
    let text = document.map(|(r, text, visible)| {
        frame = [
            r.x, r.y, r.w, r.h, visible.x, visible.y, visible.w, visible.h,
        ];
        string(text)
    });
    let ok = with_specs(controls, clip, |specs| {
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

fn with_specs<T>(
    controls: &[Control<'_>],
    clip: impl Fn(u32) -> Option<Rect>,
    f: impl FnOnce(&[Spec]) -> T,
) -> T {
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
            let mut depth = 0;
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
                Kind::MenuItem {
                    owner,
                    depth: level,
                    role,
                    symbol: icon,
                    destructive,
                } => {
                    group = owner;
                    depth = level;
                    symbol = icon.map_or(null(), &mut store);
                    if destructive {
                        flags |= 32;
                    }
                    match role {
                        MenuRole::Action => 11,
                        MenuRole::Check => 12,
                        MenuRole::Mixed => 13,
                        MenuRole::Radio => 14,
                        MenuRole::Separator => 15,
                        MenuRole::Header => 16,
                        MenuRole::Submenu => 17,
                    }
                }
            };
            let Rect { x, y, w, h } = c.bounds;
            // Menu rows already carry their visible trigger rectangle. Their
            // target ID can refer to a button in a different scroll region.
            let clip = match c.kind {
                Kind::MenuItem { .. } | Kind::ContextItem { .. } => None,
                _ => clip(c.id),
            };
            if clip.is_some() {
                flags |= 64;
            }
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
                depth,
                label: store(c.label),
                symbol,
                value,
                clip: clip.map_or([0.; 4], |r| [r.x, r.y, r.w, r.h]),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_specs_keep_owner_depth_and_state_separate_from_command_ids() {
        let rows = [
            (MenuRole::Header, 0, 0),
            (MenuRole::Submenu, 0, 0),
            (MenuRole::Check, 1, 1),
            (MenuRole::Mixed, 2, 1),
            (MenuRole::Radio, 3, 1),
            (MenuRole::Separator, 0, 0),
            (MenuRole::Action, 4, 0),
        ]
        .map(|(role, id, depth)| Control {
            id,
            kind: Kind::MenuItem {
                owner: u32::MAX,
                depth,
                role,
                symbol: (role == MenuRole::Action).then_some("trash"),
                destructive: role == MenuRole::Action,
            },
            bounds: Rect::new(0., 0., 100., 30.),
            label: "Item",
            selected: role == MenuRole::Check,
            enabled: matches!(role, MenuRole::Action | MenuRole::Submenu | MenuRole::Check),
        });
        with_specs(
            &rows,
            |_| Some(Rect::new(10., 10., 5., 5.)),
            |items| {
                assert!(items.iter().all(|item| item.group == u32::MAX));
                let fields: Vec<_> = items
                    .iter()
                    .map(|item| (item.kind, item.id, item.depth, item.flags))
                    .collect();
                assert_eq!(
                    fields,
                    [
                        (16, 0, 0, 0),
                        (17, 0, 0, 1),
                        (12, 1, 1, 3),
                        (13, 2, 1, 0),
                        (14, 3, 1, 0),
                        (15, 0, 0, 0),
                        (11, 4, 0, 33),
                    ]
                );
                assert!(items[2].symbol.is_null() && !items[6].symbol.is_null());
            },
        );
    }
}
