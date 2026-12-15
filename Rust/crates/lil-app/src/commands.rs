//! GPUI bindings for workspace actions and the two commands local to the window.

use gpui::{Context, InteractiveElement, KeyBinding, actions};
use lil_layout::Direction::{Down, Left, Right, Up};
use lil_session::Action;

use crate::view::WorkspaceView;
use Command::Workspace;

/// The key context the bindings apply in: the workspace view sets it on its root.
pub const KEY_CONTEXT: &str = "Workspace";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Workspace(Action),
    ToggleSlowMotion,
    PlayDemo,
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
    SplitRight ["cmd-d"] => Workspace(Action::Split(Right)),
    SplitDown ["cmd-shift-d"] => Workspace(Action::Split(Down)),
    SplitLeft ["cmd-alt-d"] => Workspace(Action::Split(Left)),
    SplitUp ["cmd-alt-shift-d"] => Workspace(Action::Split(Up)),
    ClosePane ["cmd-w"] => Workspace(Action::ClosePane),

    FocusLeft ["cmd-alt-left"] => Workspace(Action::Focus(Left)),
    FocusRight ["cmd-alt-right"] => Workspace(Action::Focus(Right)),
    FocusUp ["cmd-alt-up"] => Workspace(Action::Focus(Up)),
    FocusDown ["cmd-alt-down"] => Workspace(Action::Focus(Down)),
    FocusNext ["cmd-]"] => Workspace(Action::FocusNext { forward: true }),
    FocusPrevious ["cmd-["] => Workspace(Action::FocusNext { forward: false }),

    ResizeLeft ["cmd-ctrl-left"] => Workspace(Action::Resize(Left)),
    ResizeRight ["cmd-ctrl-right"] => Workspace(Action::Resize(Right)),
    ResizeUp ["cmd-ctrl-up"] => Workspace(Action::Resize(Up)),
    ResizeDown ["cmd-ctrl-down"] => Workspace(Action::Resize(Down)),

    SwapLeft ["cmd-shift-left"] => Workspace(Action::Swap(Left)),
    SwapRight ["cmd-shift-right"] => Workspace(Action::Swap(Right)),
    SwapUp ["cmd-shift-up"] => Workspace(Action::Swap(Up)),
    SwapDown ["cmd-shift-down"] => Workspace(Action::Swap(Down)),

    MoveToLeftEdge ["cmd-ctrl-shift-left"] => Workspace(Action::MoveToEdge(Left)),
    MoveToRightEdge ["cmd-ctrl-shift-right"] => Workspace(Action::MoveToEdge(Right)),
    MoveToTopEdge ["cmd-ctrl-shift-up"] => Workspace(Action::MoveToEdge(Up)),
    MoveToBottomEdge ["cmd-ctrl-shift-down"] => Workspace(Action::MoveToEdge(Down)),

    ToggleZoom ["cmd-shift-enter"] => Workspace(Action::ToggleZoom),

    NewTab ["cmd-t"] => Workspace(Action::NewTab),
    CloseTab ["cmd-shift-w"] => Workspace(Action::CloseTab),
    NextTab ["cmd-}", "cmd-shift-]", "ctrl-tab"] => Workspace(Action::NextTab { forward: true }),
    PreviousTab ["cmd-{", "cmd-shift-[", "ctrl-shift-tab"] => Workspace(Action::NextTab { forward: false }),
    MoveTabLeft ["cmd-alt-shift-left"] => Workspace(Action::MoveTab { forward: false }),
    MoveTabRight ["cmd-alt-shift-right"] => Workspace(Action::MoveTab { forward: true }),
    GoToTab1 ["cmd-1"] => Workspace(Action::GoToTab(0)),
    GoToTab2 ["cmd-2"] => Workspace(Action::GoToTab(1)),
    GoToTab3 ["cmd-3"] => Workspace(Action::GoToTab(2)),
    GoToTab4 ["cmd-4"] => Workspace(Action::GoToTab(3)),
    GoToTab5 ["cmd-5"] => Workspace(Action::GoToTab(4)),
    GoToTab6 ["cmd-6"] => Workspace(Action::GoToTab(5)),
    GoToTab7 ["cmd-7"] => Workspace(Action::GoToTab(6)),
    GoToTab8 ["cmd-8"] => Workspace(Action::GoToTab(7)),
    GoToTab9 ["cmd-9"] => Workspace(Action::GoToTab(8)),

    ToggleSlowMotion ["cmd-shift-m"] => Command::ToggleSlowMotion,
    PlayDemo ["cmd-shift-p"] => Command::PlayDemo,
}
