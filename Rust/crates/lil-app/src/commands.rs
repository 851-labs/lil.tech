//! Everything the workspace can be told to do, and the keys that say it.
//!
//! A [`Command`] is plain data, so a key press, a click and the demo's script all go through the
//! same door: [`WorkspaceView::run`].

use gpui::{Context, InteractiveElement, KeyBinding, actions};
use lil_layout::Direction::{self, Down, Left, Right, Up};

use crate::view::WorkspaceView;

/// The key context the bindings apply in: the workspace view sets it on its root.
pub const KEY_CONTEXT: &str = "Workspace";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Split(Direction),
    ClosePane,
    Focus(Direction),
    FocusNext {
        forward: bool,
    },
    Resize(Direction),
    Swap(Direction),
    MoveToEdge(Direction),
    ToggleZoom,
    NewTab,
    CloseTab,
    NextTab {
        forward: bool,
    },
    /// The tab at this place in the tab bar, counting from 0.
    GoToTab(usize),
    MoveTab {
        forward: bool,
    },
    ToggleSlowMotion,
    PlayDemo,
}

/// What a command does when its key is held down and repeats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// Nothing more: it ran when the key went down.
    Once,
    /// It runs again on every repeat.
    Again,
    /// It runs again once the active tab's panes are mostly in view.
    WhenTabsCatchUp,
    /// It runs again once the focus ring is mostly on its pane.
    WhenRingCatchesUp,
}

impl Command {
    /// A key repeats about 30 times a second, and a spring takes half a second to show one
    /// step. So what repeats does depends on where the steps lead.
    pub fn held(self) -> Held {
        match self {
            // On and off 30 times a second is half on, for as long as the key is down. And
            // going to the tab that's already active is nothing to do again.
            Command::ToggleZoom
            | Command::ToggleSlowMotion
            | Command::PlayDemo
            | Command::GoToTab(_) => Held::Once,
            // Each of these slides the row of tabs by one, and stepping through the tabs
            // wraps round. Taken faster than the row slides, the view stops following: it
            // shows the average of where it's been sent, which is the middle of the tab bar.
            // So these wait for the view, and it passes every tab in turn.
            Command::NextTab { .. } | Command::NewTab | Command::CloseTab | Command::ClosePane => {
                Held::WhenTabsCatchUp
            }
            // The same, for the focus ring going round the panes.
            Command::FocusNext { .. } => Held::WhenRingCatchesUp,
            // These run into an end (the edge of the tab, the smallest a pane gets, the end of
            // the tab bar) or add up (splits), and the springs follow at their own pace.
            Command::Split(_)
            | Command::Focus(_)
            | Command::Resize(_)
            | Command::Swap(_)
            | Command::MoveToEdge(_)
            | Command::MoveTab { .. } => Held::Again,
        }
    }
}

/// Declares a GPUI action per command, with its keys. From one table come the actions, the key
/// bindings, and the listeners that turn an action into its command.
macro_rules! commands {
    ($($action:ident [$($keys:literal),+] => $command:expr,)*) => {
        actions!(lil, [$($action),*]);

        pub fn key_bindings() -> Vec<KeyBinding> {
            vec![$($(KeyBinding::new($keys, $action, Some(KEY_CONTEXT))),+),*]
        }

        /// Makes `element` hand each action's command to the view, as one that a key asked for.
        pub fn on_actions<E: InteractiveElement>(mut element: E, cx: &mut Context<WorkspaceView>) -> E {
            $(element = element.on_action(cx.listener(|view, _: &$action, window, cx| view.key_asked_for($command, window, cx)));)*
            element
        }
    };
}

commands! {
    SplitRight ["cmd-d"] => Command::Split(Right),
    SplitDown ["cmd-shift-d"] => Command::Split(Down),
    SplitLeft ["cmd-alt-d"] => Command::Split(Left),
    SplitUp ["cmd-alt-shift-d"] => Command::Split(Up),
    ClosePane ["cmd-w"] => Command::ClosePane,

    FocusLeft ["cmd-alt-left"] => Command::Focus(Left),
    FocusRight ["cmd-alt-right"] => Command::Focus(Right),
    FocusUp ["cmd-alt-up"] => Command::Focus(Up),
    FocusDown ["cmd-alt-down"] => Command::Focus(Down),
    FocusNext ["cmd-]"] => Command::FocusNext { forward: true },
    FocusPrevious ["cmd-["] => Command::FocusNext { forward: false },

    ResizeLeft ["cmd-ctrl-left"] => Command::Resize(Left),
    ResizeRight ["cmd-ctrl-right"] => Command::Resize(Right),
    ResizeUp ["cmd-ctrl-up"] => Command::Resize(Up),
    ResizeDown ["cmd-ctrl-down"] => Command::Resize(Down),

    SwapLeft ["cmd-shift-left"] => Command::Swap(Left),
    SwapRight ["cmd-shift-right"] => Command::Swap(Right),
    SwapUp ["cmd-shift-up"] => Command::Swap(Up),
    SwapDown ["cmd-shift-down"] => Command::Swap(Down),

    MoveToLeftEdge ["cmd-ctrl-shift-left"] => Command::MoveToEdge(Left),
    MoveToRightEdge ["cmd-ctrl-shift-right"] => Command::MoveToEdge(Right),
    MoveToTopEdge ["cmd-ctrl-shift-up"] => Command::MoveToEdge(Up),
    MoveToBottomEdge ["cmd-ctrl-shift-down"] => Command::MoveToEdge(Down),

    ToggleZoom ["cmd-shift-enter"] => Command::ToggleZoom,

    NewTab ["cmd-t"] => Command::NewTab,
    CloseTab ["cmd-shift-w"] => Command::CloseTab,
    NextTab ["cmd-}", "cmd-shift-]", "ctrl-tab"] => Command::NextTab { forward: true },
    PreviousTab ["cmd-{", "cmd-shift-[", "ctrl-shift-tab"] => Command::NextTab { forward: false },
    MoveTabLeft ["cmd-alt-shift-left"] => Command::MoveTab { forward: false },
    MoveTabRight ["cmd-alt-shift-right"] => Command::MoveTab { forward: true },
    GoToTab1 ["cmd-1"] => Command::GoToTab(0),
    GoToTab2 ["cmd-2"] => Command::GoToTab(1),
    GoToTab3 ["cmd-3"] => Command::GoToTab(2),
    GoToTab4 ["cmd-4"] => Command::GoToTab(3),
    GoToTab5 ["cmd-5"] => Command::GoToTab(4),
    GoToTab6 ["cmd-6"] => Command::GoToTab(5),
    GoToTab7 ["cmd-7"] => Command::GoToTab(6),
    GoToTab8 ["cmd-8"] => Command::GoToTab(7),
    GoToTab9 ["cmd-9"] => Command::GoToTab(8),

    ToggleSlowMotion ["cmd-shift-m"] => Command::ToggleSlowMotion,
    PlayDemo ["cmd-shift-p"] => Command::PlayDemo,
}
