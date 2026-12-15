//! Run a single AppKit window with [`run`] or [`WindowOptions::run`].
//!
//! Both [`Window`] callbacks run synchronously on the main thread. Workers can
//! queue work for the app and call [`wake`]. Coordinates are in points measured
//! right and down from the top-left corner of the content area, including the
//! transparent title bar unless [WindowOptions::standard_titlebar] is enabled.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::{NonNull, null};
use std::time::Duration;

use crate::Renderer;
use lil_scene::{Color, Rect, Scene};

/// An event delivered to [`Window::input`]. Pointer coordinates can fall
/// outside the window during a drag.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A key press or repeat offered to the app. Native text entry produces
    /// [`Input::Edit`] events.
    Key {
        /// The unmodified, lowercased UTF-16 code unit or AppKit function key.
        /// Zero means the key has no single-unit representation.
        key: u32,
        /// Modifier bits. Command is 1, Shift is 2, Option is 4 and Control is 8.
        modifiers: u32,
        /// True for automatic repeats while the key stays down.
        repeated: bool,
    },
    /// The primary mouse button went down.
    Press {
        /// Points from the left edge.
        x: f32,
        /// Points from the top edge.
        y: f32,
    },
    /// Pointer movement or a drag. A move to `(-1, -1)` signals pointer exit.
    Move {
        /// Points from the left edge.
        x: f32,
        /// Points from the top edge.
        y: f32,
        /// True during a primary-button drag.
        pressed: bool,
    },
    /// The primary mouse button went up.
    Release {
        /// Points from the left edge.
        x: f32,
        /// Points from the top edge.
        y: f32,
    },
    /// The window lost keyboard focus. Clear any pending press or drag.
    Cancel,
    /// Initial content size or a change in size or backing scale.
    Resize {
        /// Content width in points.
        width: f32,
        /// Content height in points, including the title bar.
        height: f32,
    },
    /// Reduce Motion changed. Read `reduce_motion` in [`Window::input`].
    MotionPreference,
    /// A [`wake`] request reached the main thread. Check the app's work queue.
    Wake,
    /// The file at the [`watch`] path may have changed or disappeared.
    FileChanged,
    /// Accessibility requested activation of this tab ID.
    ActivateTab(u32),
    /// Accessibility requested focus for this pane ID.
    FocusPane(u32),
    /// Accessibility requested activation of this modal option ID.
    ActivateOption(u32),
    /// Accessibility activated a control. With [`WindowOptions::managed_focus`],
    /// a click or accessibility focus request on the multiline editor also
    /// sends this event. Carries the control or editor ID.
    ActivateControl(u32),
    /// Vertical scrolling at the pointer position.
    Scroll {
        /// Points from the left edge.
        x: f32,
        /// Points from the top edge.
        y: f32,
        /// Points to scroll, positive down. One coarse wheel unit is 32 points.
        delta: f32,
    },
    /// A native text editor reported a committed change or a command.
    Edit {
        /// The [`TextField::id`] or [`TextEditor::id`] that sent the event.
        field: u32,
        /// The edit or command to apply.
        action: Edit,
        /// An owned snapshot of the entire text at the time of the event.
        text: String,
    },
}

/// Both editors report [`Edit::Changed`]. Only a single-line field sends commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// The text changed. The input method has finished composing any marked text.
    Changed,
    /// Return requested submission of the current value.
    Submit,
    /// Escape requested cancellation. The app can clear or close the field.
    Cancel,
    /// Move up, for example to the previous search result.
    Up,
    /// Move down, for example to the next search result.
    Down,
}

/// A single-line field. AppKit manages the selection, composition and undo
/// history. [`set_field`] copies the strings it uses before returning.
pub struct TextField<'a> {
    /// Stable control ID. Use a different ID to start a new editing session.
    pub id: std::num::NonZeroU32,
    /// Finite bounds in window points with positive width and height.
    pub bounds: Rect,
    /// Starting text, or the current value with managed focus.
    pub initial: &'a str,
    /// Hint and accessible name at creation.
    pub placeholder: &'a str,
}

fn valid_text_rect(rect: Rect) -> bool {
    rect.w > 0. && rect.h > 0. && rect.components().into_iter().all(f32::is_finite)
}

impl TextField<'_> {
    fn validate(&self) -> Option<(CString, CString)> {
        if !valid_text_rect(self.bounds) {
            return None;
        }
        Some((
            CString::new(self.initial).ok()?,
            CString::new(self.placeholder).ok()?,
        ))
    }
}

/// Show and focus a new field, update the existing one, or dismiss it with `None`.
/// Calls outside the active window or off the main thread have no effect.
/// Nonfinite bounds, nonpositive dimensions or a NUL in either string
/// leave the current field unchanged.
///
/// Reusing the ID normally updates only the bounds. With
/// [`WindowOptions::managed_focus`], pass the current model value in
/// [`TextField::initial`] on each update. Model changes produce no [`Input::Edit`].
/// While [`editor_is_composing`] is true, managed mode keeps the current
/// editing session alive. Passing `None` hides the field. Retry the switch
/// or dismissal after composition ends.
pub fn set_field(field: Option<TextField<'_>>) {
    let Some(field) = field else {
        // SAFETY: Closing the editor ignores both strings and the clip.
        unsafe { lil_window_field(0, 0., 0., 0., 0., null(), null(), null()) }
        return;
    };
    let bounds = field.bounds;
    set_field_clipped(field, bounds);
}

/// Like [`set_field`], with a visible area in window points. The field
/// keeps its original bounds and selection while the clip changes.
/// A nonfinite clip or one with nonpositive size leaves the field unchanged.
pub fn set_field_clipped(field: TextField<'_>, clip: Rect) {
    if !valid_text_rect(clip) {
        return;
    }
    let Some((value, hint)) = field.validate() else {
        return;
    };
    let Rect { x, y, w, h } = field.bounds;
    let clip = clip.components();
    // SAFETY: Both NUL-terminated strings and the four clip coordinates
    // remain valid until AppKit copies them during this call.
    unsafe {
        lil_window_field(
            field.id.get(),
            x,
            y,
            w,
            h,
            value.as_ptr(),
            hint.as_ptr(),
            clip.as_ptr(),
        )
    }
}

/// Match the focused single-line field's text and placeholder to the canvas.
/// Call after [`set_field`]. The transparent field inherits the window appearance.
/// A stale ID, invalid style, or marked text leaves the current style unchanged.
pub fn set_field_style(id: std::num::NonZeroU32, color: Color, size: f32, bold: bool) {
    let Color { r, g, b, a } = color;
    let valid_color = [r, g, b, a].into_iter().all(|v| (0.0..=1.0).contains(&v));
    if !valid_color || !size.is_finite() || size <= 0. {
        return;
    }
    // SAFETY: The bridge checks the active window, field ID and main thread.
    unsafe { lil_window_set_field_style(id.get(), r, g, b, a, size, bold) }
}

/// A scrollable, plain-text document. [`set_editor`] borrows the text only
/// for the call. Committed changes arrive as [`Input::Edit`].
pub struct TextEditor<'a> {
    /// Stable document ID. Switching IDs starts a fresh undo history.
    pub id: std::num::NonZeroU32,
    /// Full editor bounds in window points, including the scroll area.
    pub bounds: Rect,
    /// Full UTF-8 content to load when the ID or revision changes.
    pub text: &'a str,
    /// Change this for a model replacement. Keep it stable for native typing.
    pub revision: u64,
}

/// Mount the multiline editor, update it, or close it with `None`. A new
/// document takes keyboard focus by default. With [`WindowOptions::managed_focus`],
/// call [`focus_editor`] to give it focus.
///
/// Reusing the ID and revision updates only the bounds. Selection, undo and
/// marked text survive layout changes. A different revision for the same ID
/// applies changed text as an undoable edit without echoing [`Input::Edit`].
///
/// Returns `false` off the main thread, without a window, for nonfinite bounds
/// or nonpositive dimensions, or if AppKit rejects the edit. Document changes
/// also return `false` while [`editor_is_composing`] is true. Passing `None`
/// then hides the document until you retry or show the same ID. A resize
/// for the current ID can still take effect when a text replacement fails.
pub fn set_editor(editor: Option<TextEditor<'_>>) -> bool {
    let Some(editor) = editor else {
        // SAFETY: ID zero closes the editor without reading any bytes or clip.
        return unsafe { lil_window_editor(0, 0., 0., 0., 0., null(), 0, 0, null()) };
    };
    let bounds = editor.bounds;
    set_editor_clipped(editor, bounds)
}

/// Like [`set_editor`], with a visible area in window points. Changing
/// the clip leaves the document width, line breaks and scroll position alone.
/// A nonfinite clip or one with nonpositive size returns `false`.
pub fn set_editor_clipped(editor: TextEditor<'_>, clip: Rect) -> bool {
    if !valid_text_rect(editor.bounds) || !valid_text_rect(clip) {
        return false;
    }
    let Rect { x, y, w, h } = editor.bounds;
    let clip = clip.components();
    // SAFETY: AppKit only reads the borrowed UTF-8 bytes and four clip
    // coordinates during this call.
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
            clip.as_ptr(),
        )
    }
}

/// Give the multiline editor keyboard focus, or return focus to the window
/// if the editor currently has it. Passing `false` leaves a focused single-line
/// field alone. Moving focus preserves the document's selection and undo history.
///
/// Returns `true` if the editor has the requested focus state. Returns `false`
/// off the main thread, without a mounted editor, or if composition or AppKit
/// prevents the focus change.
pub fn focus_editor(focused: bool) -> bool {
    // SAFETY: The bridge checks thread affinity and the active window.
    unsafe { lil_window_focus_editor(focused) }
}

/// Set the accessible name of the mounted multiline editor after [`set_editor`].
/// AppKit copies the label. The accessibility identifier is `lil.editor.<id>`.
///
/// Returns `false` off the main thread, without a mounted editor, or if the label
/// contains a NUL character.
pub fn set_editor_label(label: &str) -> bool {
    let Ok(label) = CString::new(label) else {
        return false;
    };
    // SAFETY: The native text view copies the borrowed UTF-8 label during this call.
    unsafe { lil_window_set_editor_label(label.as_ptr()) }
}

/// Whether an input method holds uncommitted text in either native editor.
/// Check before moving focus, switching documents or applying model edits.
/// Returns `false` off the main thread or without an active window.
pub fn editor_is_composing() -> bool {
    // SAFETY: The bridge checks thread affinity and the active window.
    unsafe { lil_window_editor_is_composing() }
}

/// Pointer shape to show over the app's content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// Standard arrow.
    #[default]
    Arrow,
    /// Horizontal resize cursor for a column divider.
    Column,
    /// Vertical resize cursor for a row divider.
    Row,
}

/// How AppKit should respond to one [`Window::input`] call. The default
/// leaves keys available to AppKit and requests no frame or drag.
#[derive(Clone, Copy, Debug, Default)]
pub struct Response {
    /// Consume a key or confirm that the requested accessibility action succeeded.
    pub handled: bool,
    /// Request a frame. Multiple requests can share the same draw.
    pub redraw: bool,
    /// On [`Input::Press`], start a native window drag or zoom on double-click.
    pub drag_window: bool,
    /// Shape to use on an unpressed [`Input::Move`] outside native editors.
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

/// Main-thread callbacks for the lifetime of a [`WindowOptions::run`] call.
/// Both receive `at` on the same uptime clock. AppKit events keep their
/// original timestamps, so queued input can predate a previous callback.
/// Frames and events with missing, nonpositive, nonfinite or future timestamps
/// use delivery time. Use [Duration::saturating_sub] to measure elapsed time.
pub trait Window {
    /// Handle one event with the current system Reduce Motion preference.
    /// Set [`Response::redraw`] to `true` when the scene needs updating.
    fn input(&mut self, at: Duration, input: Input, reduce_motion: bool) -> Response;

    /// Build the scene for the supplied content width and height in points.
    /// Its viewport size must match these dimensions. The window handles
    /// display scaling and presents the returned scene.
    ///
    /// Return `true` alongside the scene to request another frame. With no
    /// requests pending the display link pauses until the next redraw.
    fn frame(&mut self, at: Duration, width: f32, height: f32) -> (Scene, bool);
}

/// How the window appears and when its event loop ends.
#[derive(Clone, Copy)]
pub enum Mode {
    /// Activate the app and show its window until the user closes it.
    Interactive,
    /// Draw into an invisible, nonactivating window. The value is the delay
    /// in milliseconds before AppKit requests closure.
    Smoke(std::num::NonZeroU32),
}

/// Title, initial size and focus policy for a resizable window.
/// All dimensions are content sizes in points.
#[derive(Clone, Copy, Debug)]
pub struct WindowOptions<'a> {
    title: &'a str,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    managed_focus: bool,
    standard_titlebar: bool,
    system_editor: bool,
    defer_layout: bool,
}

impl<'a> WindowOptions<'a> {
    /// Configure the initial size in points and the title used by the window
    /// and its Quit menu item. The minimum defaults to one point on each axis.
    /// [`Self::run`] validates the title and dimensions before opening the window.
    pub fn new(title: &'a str, width: f32, height: f32) -> Self {
        Self {
            title,
            width,
            height,
            min_width: 1.,
            min_height: 1.,
            managed_focus: false,
            standard_titlebar: false,
            system_editor: false,
            defer_layout: false,
        }
    }

    /// Set the minimum content width and height in points. Each must be at
    /// least one point and at most the corresponding initial dimension.
    #[must_use]
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_width = width;
        self.min_height = height;
        self
    }

    /// Let the app coordinate focus across its controls and native editors.
    /// This is disabled by default.
    ///
    /// When enabled, a single-line field forwards Tab and Shift-Tab as
    /// [`Input::Key`] and accepts model changes through [`set_field`]. A click or
    /// accessibility focus request on the multiline editor sends
    /// [`Input::ActivateControl`] with its ID.
    /// Mounting it leaves focus alone until [`focus_editor`] is called.
    /// Both editors protect marked text during focus changes and keep
    /// standard selection, clipboard and undo shortcuts within AppKit.
    #[must_use]
    pub fn managed_focus(mut self, enabled: bool) -> Self {
        self.managed_focus = enabled;
        self
    }

    /// Place native controls and editors alongside the Metal scene.
    ///
    /// By default, updates from [`Window::input`] take effect immediately.
    /// When enabled, input still updates values and keyboard focus. To move
    /// or show a view, request a redraw and supply its full layout again in
    /// [`Window::frame`]. This keeps a scrolling control aligned with its label.
    #[must_use]
    pub fn defer_layout_until_frame(mut self, enabled: bool) -> Self {
        self.defer_layout = enabled;
        self
    }

    /// Let AppKit draw the title and handle dragging above the content.
    /// By default the content extends under the traffic lights.
    #[must_use]
    pub fn standard_titlebar(mut self, enabled: bool) -> Self {
        self.standard_titlebar = enabled;
        self
    }

    /// Use system document colors and the preferred body font with a
    /// full-size content view. Standard title bars already opt into this.
    #[must_use]
    pub fn system_editor(mut self, enabled: bool) -> Self {
        self.system_editor = enabled;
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

    /// Open one window on the main thread and run its event loop until close.
    /// The loop borrows `app` exclusively and detaches its callbacks before returning.
    ///
    /// # Errors
    ///
    /// The title must contain a non-whitespace character and no NUL. Dimensions
    /// must be finite, at least one point and respect the chosen minimum.
    /// Startup requires macOS 14 or later, Metal and no other active window loop.
    /// Rendering failures, callback panics that unwind, and a smoke run that
    /// receives no drawable also return an error.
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
            standard_titlebar: self.standard_titlebar,
            system_editor: self.system_editor,
            defer_layout: self.defer_layout,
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

/// Run with the title `lil` and a 520 × 340 point minimum capped at the
/// initial size. [`WindowOptions::run`] describes thread and error conditions.
pub fn run(app: &mut dyn Window, width: f32, height: f32, mode: Mode) -> Result<(), String> {
    WindowOptions::new("lil", width, height)
        .min_size(width.min(520.), height.min(340.))
        .run(app, mode)
}

/// Call after putting work in the app's queue to request [`Input::Wake`].
/// Any thread may call this function. It returns immediately. Delivery goes
/// to the active window when the main queue runs the request, if one exists.
pub fn wake() {
    // SAFETY: Only enqueues a block on the main queue, even after closure.
    unsafe { lil_window_wake() }
}

/// Replace the system clipboard with plain text, including embedded NULs.
/// Call this from an interactive window's main-thread input callback.
/// Returns `false` without an interactive window, off the main thread, or
/// if the pasteboard rejects the write.
pub fn copy_text(text: &str) -> bool {
    // SAFETY: AppKit copies the borrowed UTF-8 bytes before returning.
    unsafe { lil_window_copy_text(text.as_ptr(), text.len()) }
}

/// Watch one regular file for writes, replacement, deletion and recreation.
/// The file may be absent if its parent directory already exists. Changes
/// close together produce one [`Input::FileChanged`] after about 100 ms of quiet.
///
/// Returns `false` off the main thread, without a window, if a watch is
/// already installed, or if the path is invalid or cannot be watched.
/// The window copies the path and watches it until [`unwatch`] or window close.
pub fn watch(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    // SAFETY: AppKit copies this NUL-terminated path during the call.
    unsafe { lil_window_watch(path.as_ptr()) }
}

/// Stop the current [`watch`] so another path can be watched. Has no effect
/// off the main thread or when no watch is active.
pub fn unwatch() {
    // SAFETY: A null path cancels the main thread's active watch.
    unsafe { lil_window_watch(null()) };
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
    standard_titlebar: bool,
    system_editor: bool,
    defer_layout: bool,
}

const _: () = assert!(size_of::<NativeOptions>() == 32);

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
        clip: *const f32,
    );
    fn lil_window_set_field_style(id: u32, r: f32, g: f32, b: f32, a: f32, size: f32, bold: bool);
    fn lil_window_editor(
        id: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: *const u8,
        length: usize,
        revision: u64,
        clip: *const f32,
    ) -> bool;
    fn lil_window_set_editor_label(label: *const c_char) -> bool;
    fn lil_window_editor_is_composing() -> bool;
    fn lil_window_focus_editor(focused: bool) -> bool;
    fn lil_window_wake();
    fn lil_window_copy_text(text: *const u8, length: usize) -> bool;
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
    fn invalid_field_updates_are_distinct_from_clearing_the_text() {
        let mut field = TextField {
            id: 1.try_into().unwrap(),
            bounds: Rect::new(-2., 0., 160., 24.),
            initial: "",
            placeholder: "探す 🔎",
        };
        let (value, hint) = field.validate().unwrap();
        assert!(value.as_bytes().is_empty());
        assert_eq!(hint.to_str().unwrap(), field.placeholder);
        field.initial = "keep\0this";
        assert!(field.validate().is_none());
        field.initial = "keep";
        field.placeholder = "bad\0hint";
        assert!(field.validate().is_none());
        field.placeholder = "";
        for bounds in [
            Rect::new(f32::NAN, 0., 1., 1.),
            Rect::new(0., f32::INFINITY, 1., 1.),
            Rect::new(0., 0., f32::NEG_INFINITY, 1.),
            Rect::new(0., 0., 1., f32::NAN),
            Rect::new(0., 0., 0., 1.),
            Rect::new(0., 0., 1., -1.),
        ] {
            field.bounds = bounds;
            assert!(field.validate().is_none());
        }
    }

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
