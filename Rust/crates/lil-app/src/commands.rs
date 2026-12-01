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

impl Command {
    /// What the command does, in a couple of words.
    pub fn label(self) -> String {
        let direction = |direction: Direction| format!("{direction:?}").to_lowercase();
        match self {
            Command::Split(to) => format!("split {}", direction(to)),
            Command::ClosePane => "close pane".into(),
            Command::Focus(to) => format!("focus {}", direction(to)),
            Command::FocusNext { forward: true } => "focus next".into(),
            Command::FocusNext { forward: false } => "focus previous".into(),
            Command::Resize(to) => format!("resize {}", direction(to)),
            Command::Swap(to) => format!("swap {}", direction(to)),
            Command::MoveToEdge(to) => format!("move to {} edge", direction(to)),
            Command::ToggleZoom => "zoom".into(),
            Command::NewTab => "new tab".into(),
            Command::CloseTab => "close tab".into(),
            Command::NextTab { forward: true } => "next tab".into(),
            Command::NextTab { forward: false } => "previous tab".into(),
            Command::GoToTab(index) => format!("tab {}", index + 1),
            Command::MoveTab { forward: true } => "move tab right".into(),
            Command::MoveTab { forward: false } => "move tab left".into(),
            Command::ToggleSlowMotion => "slow motion".into(),
            Command::PlayDemo => "play demo".into(),
        }
    }

    /// The command's first key binding, as macOS writes shortcuts: `⌘⇧D`.
    pub fn shortcut(self) -> Option<String> {
        let (_, keys) = BINDINGS.iter().find(|(command, _)| *command == self)?;
        Some(
            keys[0]
                .split('-')
                .map(|key| match key {
                    "cmd" => "⌘".to_string(),
                    "shift" => "⇧".to_string(),
                    "alt" => "⌥".to_string(),
                    "ctrl" => "⌃".to_string(),
                    "left" => "←".to_string(),
                    "right" => "→".to_string(),
                    "up" => "↑".to_string(),
                    "down" => "↓".to_string(),
                    "enter" => "↩".to_string(),
                    "tab" => "⇥".to_string(),
                    "{" => "⇧[".to_string(),
                    "}" => "⇧]".to_string(),
                    key => key.to_uppercase(),
                })
                .collect(),
        )
    }
}

/// Declares a GPUI action per command, with its keys. From one table come the actions, the key
/// bindings, the listeners that turn an action into its command, and the keys shown beside a command that just ran.
macro_rules! commands {
    ($($action:ident [$($keys:literal),+] => $command:expr,)*) => {
        actions!(lil, [$($action),*]);

        /// Every command with its keys. The first key is the one shown when the command runs.
        pub const BINDINGS: &[(Command, &[&str])] = &[$(($command, &[$($keys),+])),*];

        pub fn key_bindings() -> Vec<KeyBinding> {
            vec![$($(KeyBinding::new($keys, $action, Some(KEY_CONTEXT))),+),*]
        }

        /// Makes `element` run each action's command on the view.
        pub fn on_actions<E: InteractiveElement>(mut element: E, cx: &mut Context<WorkspaceView>) -> E {
            $(element = element.on_action(cx.listener(|view, _: &$action, _, cx| view.run($command, cx)));)*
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
