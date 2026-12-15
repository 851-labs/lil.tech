use lil_layout::{Direction, Workspace};

/// How far a resize key moves a divider, in points.
const RESIZE_STEP: f32 = 48.0;

/// Operations shared by shortcuts, scripts and headless callers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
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
    /// The tab at this place in the tab bar, counting from zero.
    GoToTab(usize),
    MoveTab {
        forward: bool,
    },
}

impl Action {
    pub(super) fn can_repeat(self, workspace: &Workspace) -> bool {
        match self {
            Self::ToggleZoom | Self::GoToTab(_) => false,
            // Cycling faster than the view moves leaves the highlight hovering
            // in the middle. Wait until the previous destination is in view.
            Self::NextTab { .. } | Self::NewTab | Self::CloseTab | Self::ClosePane => {
                workspace.shows_active_tab()
            }
            Self::FocusNext { .. } => workspace.ring_is_on_focused_pane(),
            Self::Split(_)
            | Self::Focus(_)
            | Self::Resize(_)
            | Self::Swap(_)
            | Self::MoveToEdge(_)
            | Self::MoveTab { .. } => true,
        }
    }

    pub(super) fn apply(self, workspace: &mut Workspace) {
        match self {
            Self::Split(direction) => {
                workspace.split(direction);
            }
            Self::ClosePane => workspace.close_pane(),
            Self::Focus(direction) => workspace.focus(direction),
            Self::FocusNext { forward } => workspace.focus_next(forward),
            Self::Resize(direction) => workspace.resize(direction, RESIZE_STEP),
            Self::Swap(direction) => workspace.swap(direction),
            Self::MoveToEdge(direction) => workspace.move_to_edge(direction),
            Self::ToggleZoom => workspace.toggle_zoom(),
            Self::NewTab => {
                workspace.new_tab();
            }
            Self::CloseTab => workspace.close_tab(),
            Self::NextTab { forward } => workspace.next_tab(forward),
            Self::GoToTab(index) => workspace.go_to_tab(index),
            Self::MoveTab { forward } => workspace.move_tab(forward),
        }
    }
}
