use crate::{Action, Input, Rect, Ui};
use std::time::Duration;

/// The app owns its data. A runtime owns the current layout and interaction state.
/// Keep the same control ID when reordering, filtering or resizing a view.
pub trait App {
    /// A small typed message shared by controls, keyboard shortcuts and scripts.
    type Action: Copy + 'static;

    /// Only listed operations are available to scripts. Empty by default.
    const ACTIONS: &'static [Action<Self::Action>] = &[];

    /// Describe the current UI using points measured from the window's top left.
    fn view(&self, ui: &mut Ui<Self::Action>);

    /// Apply a typed action. A rejected action should leave the model unchanged.
    fn update(&mut self, action: Self::Action) -> Result<(), String>;

    /// Public summary for the CLI. Keep private text out of this string.
    fn status(&self) -> String {
        String::new()
    }

    /// Handle an explicit script invocation. Override for parameterized actions.
    fn invoke(&mut self, action: Self::Action, argument: Option<&str>) -> Result<String, String> {
        if argument.is_some() {
            return Err("this action takes no argument".into());
        }
        self.update(action)?;
        Ok(self.status())
    }

    /// Resolve an app shortcut before the default key behavior. Check modifiers
    /// and `repeated` when a key should only fire once.
    fn shortcut(&self, _key: KeyPress) -> Option<Self::Action> {
        None
    }

    /// Handle custom gestures, scrolling, editing or resize before stock controls.
    /// Return true to consume the event and invalidate the view.
    fn event(&mut self, _event: &Event, _cx: Context) -> bool {
        false
    }

    /// Return a pending focus request once, after the view has been rebuilt.
    /// The control must be visible and enabled. Focusing it won't run its action.
    fn take_focus(&mut self) -> Option<u32> {
        None
    }

    /// Sample app motion at a frame or input timestamp. The clock may repeat
    /// when applying an action at the same time as its input. While this returns
    /// true the runtime requests frames. The final sample is always displayed.
    fn animate(&mut self, _at: Duration, _reduced_motion: bool) -> bool {
        false
    }
}

/// The context supplied to [App::event] uses the same clock as [App::animate].
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub at: Duration,
    pub bounds: Rect,
    pub reduced_motion: bool,
    pub focused: Option<u32>,
}

/// Input to the portable runtime. Points are relative to the window, positive Y down.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Input(Input),
    Key(KeyPress),
    Scroll {
        x: f32,
        y: f32,
        delta: f32,
    },
    Resize {
        width: f32,
        height: f32,
    },
    /// Committed field contents. Composition is managed by the native editor.
    Edit {
        id: u32,
        text: String,
    },
    Submit(u32),
}

/// A key independent of the platform's key codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Tab,
    Enter,
    Space,
    Backspace,
    Delete,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

/// Shortcut input. Character keys carry their unshifted value where available.
/// Text input goes through [Event::Edit], including IME composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    pub shift: bool,
    pub command: bool,
    pub control: bool,
    pub alt: bool,
    pub repeated: bool,
}

impl KeyPress {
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
