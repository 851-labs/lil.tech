//! One AppKit event loop and an on-demand Metal display link. All callbacks
//! run synchronously on the main thread. Workers may only call [wake].

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::NonNull;
use std::time::Duration;

use crate::Renderer;
use lil_scene::{Rect, Scene};

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Key {
        key: u32,
        modifiers: u32,
        repeated: bool,
    },
    Press {
        x: f32,
        y: f32,
    },
    Move {
        x: f32,
        y: f32,
        pressed: bool,
    },
    Release {
        x: f32,
        y: f32,
    },
    Cancel,
    Resize {
        width: f32,
        height: f32,
    },
    MotionPreference,
    Wake,
    FileChanged,
    ActivateTab(u32),
    FocusPane(u32),
    ActivateOption(u32),
    ActivateControl(u32),
    Scroll {
        x: f32,
        y: f32,
        delta: f32,
    },
    Edit {
        field: u32,
        action: Edit,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Changed,
    Submit,
    Cancel,
    Up,
    Down,
}

/// AppKit owns editing, selection, marked text and undo while this ID is active.
pub struct TextField<'a> {
    pub id: std::num::NonZeroU32,
    pub bounds: Rect,
    pub initial: &'a str,
    pub placeholder: &'a str,
}

/// A new ID initializes the text. By default, subsequent calls only move
/// the field. With [WindowOptions::managed_focus], pass the current model
/// in `initial` each frame. Changes apply without echoing [Input::Edit] or
/// interrupting marked text. If [editor_is_composing] is true in managed
/// mode, retry switching or dismissing the field after composition ends.
pub fn set_field(field: Option<TextField<'_>>) {
    let Some(field) = field else {
        // SAFETY: Closing the editor ignores both strings.
        unsafe { lil_window_field(0, 0., 0., 0., 0., std::ptr::null(), std::ptr::null()) }
        return;
    };
    let value = CString::new(field.initial).unwrap_or_default();
    let hint = CString::new(field.placeholder).unwrap_or_default();
    let Rect { x, y, w, h } = field.bounds;
    // SAFETY: Both NUL-terminated strings are valid until AppKit copies them.
    unsafe { lil_window_field(field.id.get(), x, y, w, h, value.as_ptr(), hint.as_ptr()) }
}

/// A scrollable plain-text document. Committed edits arrive as
/// [Input::Edit] with this field ID and [Edit::Changed].
pub struct TextEditor<'a> {
    pub id: std::num::NonZeroU32,
    pub bounds: Rect,
    pub text: &'a str,
    /// Change this for deliberate model edits. Typing needs no increment.
    pub revision: u64,
}

/// Mount a document, update its frame, or close it with `None`. Reusing
/// the ID and revision preserves selection, undo history and composition.
/// A new revision replaces the text as an undoable edit without echoing it.
/// Returns false outside a window, for invalid bounds, or when composition
/// prevents changing the document. Check [editor_is_composing] before writes.
pub fn set_editor(editor: Option<TextEditor<'_>>) -> bool {
    let Some(editor) = editor else {
        // SAFETY: ID zero closes the editor without reading any bytes.
        return unsafe { lil_window_editor(0, 0., 0., 0., 0., std::ptr::null(), 0, 0) };
    };
    let Rect { x, y, w, h } = editor.bounds;
    if ![x, y, w, h].into_iter().all(f32::is_finite) || w <= 0. || h <= 0. {
        return false;
    }
    // SAFETY: AppKit only reads the borrowed UTF-8 bytes during this call.
    unsafe {
        lil_window_editor(
            editor.id.get(),
            x,
            y,
            w,
            h,
            editor.text.as_ptr(),
            editor.text.len(),
            editor.revision,
        )
    }
}

/// Give the mounted multiline editor keyboard focus or return it to the
/// window. Moving focus preserves selection and undo. Returns false if the
/// editor is absent or an input method is still composing text.
pub fn focus_editor(focused: bool) -> bool {
    // SAFETY: The bridge checks thread affinity and the active window.
    unsafe { lil_window_focus_editor(focused) }
}

/// Name the mounted multiline editor for accessibility. Call after [set_editor].
/// Returns false outside a window, off the main thread, without a mounted
/// editor, or if the label contains a NUL character.
pub fn set_editor_label(label: &str) -> bool {
    let Ok(label) = CString::new(label) else {
        return false;
    };
    // SAFETY: The native text view copies the borrowed UTF-8 label during this call.
    unsafe { lil_window_set_editor_label(label.as_ptr()) }
}

/// On the main thread, reports whether either native editor has marked text.
/// Check before changing focus, switching documents, or applying model edits.
pub fn editor_is_composing() -> bool {
    // SAFETY: The bridge checks thread affinity and the active window.
    unsafe { lil_window_editor_is_composing() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Column,
    Row,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Response {
    pub handled: bool,
    pub redraw: bool,
    pub drag_window: bool,
    pub cursor: Cursor,
}

impl Response {
    fn flags(self) -> u32 {
        u32::from(self.handled)
            | (u32::from(self.redraw) << 1)
            | (u32::from(self.drag_window) << 2)
            | match self.cursor {
                Cursor::Arrow => 0,
                Cursor::Column => 16,
                Cursor::Row => 32,
            }
    }
}

pub trait Window {
    fn input(&mut self, at: Duration, input: Input, reduce_motion: bool) -> Response;

    /// Return the scene to present and whether to request another frame.
    fn frame(&mut self, at: Duration, width: f32, height: f32) -> (Scene, bool);
}

/// A smoke run draws into an invisible window, never activates the app and
/// ends after the given interval. Normal windows run until the user closes them.
#[derive(Clone, Copy)]
pub enum Mode {
    Interactive,
    Smoke(std::num::NonZeroU32),
}

/// A resizable window. All dimensions are content sizes in points.
#[derive(Clone, Copy, Debug)]
pub struct WindowOptions<'a> {
    title: &'a str,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    managed_focus: bool,
}

impl<'a> WindowOptions<'a> {
    /// The title names the window and its Quit menu item. The app draws
    /// the full content area, including the transparent title bar.
    pub fn new(title: &'a str, width: f32, height: f32) -> Self {
        Self {
            title,
            width,
            height,
            min_width: 1.,
            min_height: 1.,
            managed_focus: false,
        }
    }

    /// Set the minimum content size, up to the initial size.
    #[must_use]
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_width = width;
        self.min_height = height;
        self
    }

    /// Opt in to app-managed focus. Single-line fields send Tab and Shift-Tab
    /// as [Input::Key]. Clicking the multiline editor sends [Input::ActivateControl]
    /// with its ID. Mounting it leaves focus alone until [focus_editor] is called.
    #[must_use]
    pub fn managed_focus(mut self, enabled: bool) -> Self {
        self.managed_focus = enabled;
        self
    }

    fn validate(&self) -> Result<CString, String> {
        if !self.width.is_finite()
            || !self.height.is_finite()
            || self.width < 1.
            || self.height < 1.
        {
            return Err("invalid window size".into());
        }
        if !(1.0..=self.width).contains(&self.min_width)
            || !(1.0..=self.height).contains(&self.min_height)
        {
            return Err("invalid minimum window size".into());
        }
        if self.title.trim().is_empty() {
            return Err("empty window title".into());
        }
        CString::new(self.title).map_err(|_| "window title contains a NUL character".into())
    }

    /// Run on the main thread. Sizes must be finite and at least one point.
    pub fn run(self, app: &mut dyn Window, mode: Mode) -> Result<(), String> {
        let title = self.validate()?;
        let renderer = Renderer::new()?;
        let device = renderer.device();
        let state = RefCell::new(State {
            app,
            renderer,
            error: None,
        });
        let smoke_ms = match mode {
            Mode::Interactive => 0,
            Mode::Smoke(ms) => ms.get(),
        };
        let options = NativeOptions {
            title: title.as_ptr(),
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            smoke_ms,
            managed_focus: self.managed_focus,
        };
        // SAFETY: AppKit rejects nested and off-main runs. The UTF-8 title,
        // device and callback state live through the call, which detaches all
        // observers on exit.
        let code = unsafe {
            lil_window_run(
                std::ptr::from_ref(&state).cast_mut().cast(),
                device,
                options,
                input,
                frame,
            )
        };
        if let Some(error) = state.into_inner().error {
            return Err(error);
        }
        match code {
            0 => Ok(()),
            2 => Err("the smoke window received no drawable".into()),
            _ => {
                Err("could not start AppKit on the main thread (macOS 14 or later required)".into())
            }
        }
    }
}

/// Run a window with the original lil title and 520 × 340 minimum, capped
/// at the initial size. Use [WindowOptions] to set your own title and minimum.
pub fn run(app: &mut dyn Window, width: f32, height: f32, mode: Mode) -> Result<(), String> {
    WindowOptions::new("lil", width, height)
        .min_size(width.min(520.), height.min(340.))
        .run(app, mode)
}

/// Notify the window after putting work in the main thread's queue.
pub fn wake() {
    // SAFETY: Only enqueues a block on the main queue, even after closure.
    unsafe { lil_window_wake() }
}

/// Watch one file until this window closes. Call once on the main thread
/// during [run]. The file may be absent if its directory already exists.
pub fn watch(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    // SAFETY: AppKit copies this NUL-terminated path during the call.
    unsafe { lil_window_watch(path.as_ptr()) }
}

/// Stop observing the file when the owning pane closes.
pub fn unwatch() {
    // SAFETY: A null path cancels the main thread's active watch.
    unsafe { lil_window_watch(std::ptr::null()) };
}

struct State<'a> {
    app: &'a mut dyn Window,
    renderer: Renderer,
    error: Option<String>,
}

// Keep the lifetime of every borrow inside the callback. AppKit can call
// back synchronously while presenting a frame or processing a notification.
unsafe fn callback<T: Copy>(
    context: *mut c_void,
    busy: T,
    failed: T,
    f: impl FnOnce(&mut State<'_>) -> Result<T, String>,
) -> T {
    // SAFETY: lil_window_run passes the address created in run, on this thread.
    let state = unsafe { &*context.cast::<RefCell<State<'_>>>() };
    let Ok(mut state) = state.try_borrow_mut() else {
        return busy;
    };
    if state.error.is_some() {
        return failed;
    }
    state.error = Some(match catch_unwind(AssertUnwindSafe(|| f(&mut state))) {
        Ok(Ok(value)) => return value,
        Ok(Err(error)) => error,
        Err(_) => "window callback panicked".into(),
    });
    // A frame cannot ask AppKit to close. The next input callback can.
    wake();
    failed
}

#[repr(C)]
struct NativeOptions {
    title: *const c_char,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    smoke_ms: u32,
    managed_focus: bool,
}

#[repr(C)]
struct Event {
    time: f64,
    kind: u32,
    key: u32,
    modifiers: u32,
    repeated: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    scale: f32,
    reduce_motion: u32,
    scroll: f32,
    field_id: u32,
    text: *const u8,
    text_len: usize,
}
const _: () = assert!(size_of::<Event>() == 72);

impl Event {
    // For an edit, text points to text_len bytes until this function returns.
    unsafe fn input(&self) -> Option<Input> {
        let (x, y) = (self.x, self.y);
        Some(match self.kind {
            1 => Input::Key {
                key: self.key,
                modifiers: self.modifiers,
                repeated: self.repeated != 0,
            },
            2 => Input::Press { x, y },
            3 | 4 => Input::Move {
                x,
                y,
                pressed: self.kind == 4,
            },
            5 => Input::Release { x, y },
            6 => Input::Cancel,
            7 => Input::Resize {
                width: self.width,
                height: self.height,
            },
            8 => Input::MotionPreference,
            9 => Input::Wake,
            10 => Input::ActivateTab(self.key),
            11 => Input::FocusPane(self.key),
            12 => Input::Scroll {
                x,
                y,
                delta: self.scroll,
            },
            13 if !self.text.is_null() => Input::Edit {
                field: self.field_id,
                action: match self.key {
                    1 => Edit::Changed,
                    2 => Edit::Submit,
                    3 => Edit::Cancel,
                    4 => Edit::Up,
                    5 => Edit::Down,
                    _ => return None,
                },
                // SAFETY: The native text view lends this UTF-8 slice for the callback.
                text: String::from_utf8_lossy(unsafe {
                    std::slice::from_raw_parts(self.text, self.text_len)
                })
                .into_owned(),
            },
            14 => Input::ActivateOption(self.key),
            15 => Input::FileChanged,
            16 => Input::ActivateControl(self.key),
            _ => return None,
        })
    }
}

const CLOSE_WINDOW: u32 = 8;

unsafe extern "C" fn input(context: *mut c_void, event: *const Event) -> u32 {
    // SAFETY: Both pointers are valid for this call by window.h.
    unsafe {
        callback(context, 0, CLOSE_WINDOW, |state| {
            let e = &*event;
            Ok(e.input().map_or(0, |input| {
                state
                    .app
                    .input(Duration::from_secs_f64(e.time), input, e.reduce_motion != 0)
                    .flags()
            }))
        })
    }
}

unsafe extern "C" fn frame(
    context: *mut c_void,
    time: f64,
    width: f32,
    height: f32,
    scale: f32,
    drawable: *mut c_void,
) -> bool {
    // SAFETY: AppKit borrows context and its device's drawable until we return.
    unsafe {
        callback(context, true, false, |state| {
            let (scene, more) = state
                .app
                .frame(Duration::from_secs_f64(time), width, height);
            let target = NonNull::new(drawable).ok_or("missing Metal drawable")?;
            state.renderer.present(&scene, scale, target)?;
            Ok(more)
        })
    }
}

unsafe extern "C" {
    fn lil_window_field(
        id: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        value: *const c_char,
        hint: *const c_char,
    );
    fn lil_window_editor(
        id: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: *const u8,
        length: usize,
        revision: u64,
    ) -> bool;
    fn lil_window_set_editor_label(label: *const c_char) -> bool;
    fn lil_window_editor_is_composing() -> bool;
    fn lil_window_focus_editor(focused: bool) -> bool;
    fn lil_window_wake();
    fn lil_window_watch(path: *const c_char) -> bool;
    fn lil_window_run(
        context: *mut c_void,
        device: *mut c_void,
        options: NativeOptions,
        input: unsafe extern "C" fn(*mut c_void, *const Event) -> u32,
        frame: unsafe extern "C" fn(*mut c_void, f64, f32, f32, f32, *mut c_void) -> bool,
    ) -> c_int;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_title_is_utf8_and_minimum_can_equal_initial_size() {
        let options = WindowOptions::new("手紙 ✉️", 300., 200.).min_size(300., 200.);
        assert_eq!(options.validate().unwrap().to_str().unwrap(), "手紙 ✉️");
        assert!(WindowOptions::new("Tiny", 160., 90.).validate().is_ok());
    }

    #[test]
    fn invalid_window_options_are_rejected_before_opening() {
        for title in ["", "  ", "before\0after"] {
            assert!(WindowOptions::new(title, 800., 500.).validate().is_err());
        }
        let options = WindowOptions::new("Mail", 800., 500.);
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1., 0., 0.25] {
            assert!(WindowOptions::new("Mail", value, 500.).validate().is_err());
            assert!(WindowOptions::new("Mail", 800., value).validate().is_err());
            assert!(options.min_size(value, 100.).validate().is_err());
            assert!(options.min_size(100., value).validate().is_err());
        }
        assert!(options.min_size(801., 500.).validate().is_err());
        assert!(options.min_size(800., 501.).validate().is_err());
    }
}
