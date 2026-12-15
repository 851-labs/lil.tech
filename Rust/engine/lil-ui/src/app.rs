use crate::{Action, Input, Rect, Ui};
use std::time::Duration;

/// The app owns its data. A runtime owns the current layout and interaction state.
/// Keep the same control ID when reordering, filtering or resizing a view.
pub trait App {
    /// A small typed message shared by controls, keyboard shortcuts and scripts.
    type Action: Copy + 'static;

    /// Operations exposed to scripts, in discovery order. Empty by default.
    /// Use [crate::Action::text] for an operation that requires a string argument.
    const ACTIONS: &'static [Action<Self::Action>] = &[];

    /// Describe the current UI using points measured from the window's top left.
    fn view(&self, ui: &mut Ui<Self::Action>);

    /// Apply a typed action. Success triggers a view rebuild.
    /// Leave the model unchanged on error. For controls and shortcuts, the
    /// runtime stores the error for [crate::Runtime::take_error].
    fn update(&mut self, action: Self::Action) -> Result<(), String>;

    /// Public summary for the CLI. Keep private text out of this string.
    fn status(&self) -> String {
        String::new()
    }

    /// Handle a script invocation after the catalog checks the name and arguments.
    ///
    /// The default rejects text arguments, calls [Self::update] and returns
    /// [Self::status] on success. Override this to handle text, including
    /// `Some("")` for an explicitly supplied empty string.
    fn invoke(&mut self, action: Self::Action, argument: Option<&str>) -> Result<String, String> {
        if argument.is_some() {
            return Err("this action takes no argument".into());
        }
        self.update(action)?;
        Ok(self.status())
    }

    /// Resolve an app shortcut before the default key behavior. Check modifiers
    /// and [KeyPress::repeated] when a key should only fire once.
    /// Return `None` to allow ordinary focus traversal and activation.
    fn shortcut(&self, _key: KeyPress) -> Option<Self::Action> {
        None
    }

    /// Handle custom gestures, scrolling, editing or resize before stock controls.
    /// Return `true` to consume the event and rebuild the view. Returning
    /// `false` leaves keys available to [Self::shortcut]. A resize always
    /// rebuilds the view, including the initial resize before the first layout.
    fn event(&mut self, _event: &Event, _cx: Context) -> bool {
        false
    }

    /// Return a pending focus request once, after the view has been rebuilt.
    /// The control must be visible and enabled. Focusing it won't run its action.
    /// An invalid ID leaves focus unchanged. With no request and no current
    /// focus, the first newly added multiline editor receives focus.
    fn take_focus(&mut self) -> Option<u32> {
        None
    }

    /// Return a pending request to copy plain text to the clipboard, once.
    /// Set an `Option<String>` in the model when handling a Copy action and
    /// return `self.pending_copy.take()` here. Leave it empty for other actions.
    ///
    /// Only an interactive window writes the system clipboard. A headless
    /// host can inspect the request with [crate::Runtime::take_clipboard_text].
    ///
    /// ```
    /// use lil_ui::{Action, App, Runtime, Ui};
    /// use std::time::Duration;
    ///
    /// struct Example { pending_copy: Option<String> }
    /// impl App for Example {
    ///     type Action = ();
    ///     const ACTIONS: &'static [Action<()>] = &[Action::new("copy", "Copy code", ())];
    ///     fn view(&self, ui: &mut Ui<()>) {
    ///         ui.button(1, ui.bounds(), "Copy", (), Default::default());
    ///     }
    ///     fn update(&mut self, (): ()) -> Result<(), String> {
    ///         self.pending_copy = Some("fn main() {}\n".into());
    ///         Ok(())
    ///     }
    ///     fn take_clipboard_text(&mut self) -> Option<String> {
    ///         self.pending_copy.take()
    ///     }
    /// }
    ///
    /// let mut rt = Runtime::new(Example { pending_copy: None }, 100., 32.);
    /// rt.command(Duration::ZERO, "copy").unwrap();
    /// rt.draw(Duration::ZERO);
    /// assert!(!rt.inspect().contains("fn main"));
    /// assert_eq!(rt.take_clipboard_text().as_deref(), Some("fn main() {}\n"));
    /// assert_eq!(rt.take_clipboard_text(), None);
    /// ```
    fn take_clipboard_text(&mut self) -> Option<String> {
        None
    }

    /// Sample motion at the current runtime timestamp. The same timestamp
    /// can occur before and after an action. Use the reduced motion flag to
    /// simplify or skip animation. Return `true` while more frames are needed.
    /// The runtime rebuilds the view once more when motion stops.
    fn animate(&mut self, _at: Duration, _reduced_motion: bool) -> bool {
        false
    }
}

/// The context supplied to [App::event] uses the same clock as [App::animate].
#[derive(Clone, Copy, Debug)]
pub struct Context {
    /// Time on the runtime clock. Late events use the latest timestamp.
    pub at: Duration,
    /// Window bounds in points, using the new size during [Event::Resize].
    /// Negative or nonfinite dimensions become zero.
    pub bounds: Rect,
    /// Whether the app should reduce or skip motion for this event.
    pub reduced_motion: bool,
    /// ID of the control with keyboard focus before this event is handled.
    pub focused: Option<u32>,
}

/// Input to the portable runtime. Points are relative to the window, positive Y down.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A pointer event, focus traversal or control activation.
    Input(Input),
    /// A key press available to [App::shortcut] if [App::event] lets it through.
    Key(KeyPress),
    /// A vertical scroll at the pointer position.
    Scroll {
        /// Pointer position in points from the left edge.
        x: f32,
        /// Pointer position in points from the top edge.
        y: f32,
        /// Scroll distance in points. Positive values scroll down.
        delta: f32,
    },
    /// A new window size. [Context::bounds] provides the dimensions used for layout.
    Resize {
        /// Requested width in points.
        width: f32,
        /// Requested height in points.
        height: f32,
    },
    /// A committed change to a field or multiline editor. The native editor
    /// manages composition. The runtime drops edits for controls that lost focus.
    Edit {
        /// ID of the focused field or editor.
        id: u32,
        /// Full contents after the change, including an empty string on clear.
        text: String,
    },
    /// Return submitted the focused single-line field with this ID.
    /// Read the value saved from [Self::Edit].
    Submit(u32),
}

/// A key independent of the platform's key codes.
///
/// When the app leaves a key unhandled, the runtime handles Tab, Shift-Tab,
/// Enter and Space. Escape cancels a pending click even when the app handles it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A character for shortcut matching, unshifted where available.
    Char(char),
    /// Tab advances focus to the next enabled control. Shift-Tab goes backward.
    Tab,
    /// Return or Enter. An unmodified initial press activates the focused control.
    Enter,
    /// Space bar. An unmodified initial press activates the focused control.
    Space,
    /// Backward delete, labeled Delete on many Mac keyboards.
    Backspace,
    /// Forward delete.
    Delete,
    /// Escape, including a cancel request from a single-line field.
    Escape,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Home, typically used to move to the beginning of a line or list.
    Home,
    /// End, typically used to move to the end of a line or list.
    End,
    /// Page Up, typically used to move back one viewport.
    PageUp,
    /// Page Down, typically used to advance one viewport.
    PageDown,
}

/// Shortcut input. Character keys carry their unshifted value where available.
/// [Event::Edit] carries text after an input method commits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPress {
    /// Key used for shortcut matching.
    pub key: Key,
    /// Whether Shift was held.
    pub shift: bool,
    /// Whether Command was held.
    pub command: bool,
    /// Whether Control was held.
    pub control: bool,
    /// Whether Alt or Option was held.
    pub alt: bool,
    /// Whether the system repeated the press while the key was held.
    pub repeated: bool,
}

impl KeyPress {
    /// An initial key press with all modifiers released.
    pub const fn new(key: Key) -> Self {
        Self {
            key,
            shift: false,
            command: false,
            control: false,
            alt: false,
            repeated: false,
        }
    }

    pub(crate) fn control_event(self) -> Option<Input> {
        if self.command || self.control || self.alt {
            return None;
        }
        let repeated = self.repeated;
        Some(match self.key {
            Key::Tab => Input::Tab {
                reverse: self.shift,
            },
            Key::Enter if !self.shift => Input::Return { repeated },
            Key::Space if !self.shift => Input::Space { repeated },
            _ => return None,
        })
    }
}
