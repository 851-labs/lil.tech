//! The CLI and MCP use the same verbs, arguments and workspace actions.

use crate::{Action, control::Command};
use lil_layout::{Direction, PaneId, TabId};

pub struct Operation {
    pub verb: &'static str,
    pub description: &'static str,
    binding: Binding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Argument {
    None,
    Id,
    Direction(&'static [&'static str]),
}

enum Binding {
    Fixed(Command),
    SelectTab,
    SelectPane,
    Side(fn(Direction) -> Action),
    Focus,
    MoveTab,
}

use Binding::*;

impl Operation {
    const fn new(verb: &'static str, description: &'static str, binding: Binding) -> Self {
        Self {
            verb,
            description,
            binding,
        }
    }

    pub fn argument(&self) -> Argument {
        match self.binding {
            Fixed(_) => Argument::None,
            SelectTab | SelectPane => Argument::Id,
            Side(_) => Argument::Direction(&["left", "right", "up", "down"]),
            Focus => Argument::Direction(&["left", "right", "up", "down", "next", "prev"]),
            MoveTab => Argument::Direction(&["left", "right"]),
        }
    }

    pub fn read_only(&self) -> bool {
        matches!(self.binding, Fixed(Command::Status | Command::Layout))
    }

    pub fn destructive(&self) -> bool {
        matches!(
            self.binding,
            Fixed(Command::Run(Action::ClosePane | Action::CloseTab))
        )
    }

    fn bind(&self, word: Option<&str>) -> Option<Command> {
        if let Fixed(command) = self.binding {
            return word.is_none().then_some(command);
        }
        let arg = word?;
        if let Argument::Direction(choices) = self.argument()
            && !choices.contains(&arg)
        {
            return None;
        }
        let direction = || match arg {
            "left" => Some(Direction::Left),
            "right" => Some(Direction::Right),
            "up" => Some(Direction::Up),
            "down" => Some(Direction::Down),
            _ => None,
        };
        Some(match self.binding {
            SelectTab | SelectPane => {
                if !arg.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let id = arg.parse::<std::num::NonZeroU32>().ok()?.get();
                if matches!(self.binding, SelectTab) {
                    Command::Select(TabId(id))
                } else {
                    Command::Focus(PaneId(id))
                }
            }
            MoveTab => Command::Run(Action::MoveTab {
                forward: arg == "right",
            }),
            Focus if matches!(arg, "next" | "prev") => Command::Run(Action::FocusNext {
                forward: arg == "next",
            }),
            Focus => Command::Run(Action::Focus(direction()?)),
            Side(action) => Command::Run(action(direction()?)),
            _ => return None,
        })
    }
}

const fn action(action: Action) -> Binding {
    Fixed(Command::Run(action))
}

pub const OPERATIONS: &[Operation] = &[
    Operation::new(
        "status",
        "Read the live tab and pane IDs, focus and zoom.",
        Fixed(Command::Status),
    ),
    Operation::new(
        "layout",
        "Read the active tab's settled rectangles in window points.",
        Fixed(Command::Layout),
    ),
    Operation::new(
        "tab select",
        "Activate a tab by its ID from status.",
        SelectTab,
    ),
    Operation::new(
        "tab new",
        "Create and activate a tab.",
        action(Action::NewTab),
    ),
    Operation::new(
        "tab close",
        "Close the active tab and its panes.",
        action(Action::CloseTab),
    ),
    Operation::new(
        "tab next",
        "Activate the next tab.",
        action(Action::NextTab { forward: true }),
    ),
    Operation::new(
        "tab prev",
        "Activate the previous tab.",
        action(Action::NextTab { forward: false }),
    ),
    Operation::new("tab move", "Move the active tab one position.", MoveTab),
    Operation::new(
        "pane select",
        "Focus a pane in the active tab by ID.",
        SelectPane,
    ),
    Operation::new(
        "pane close",
        "Close the focused pane.",
        action(Action::ClosePane),
    ),
    Operation::new(
        "pane zoom",
        "Toggle zoom on the focused pane.",
        action(Action::ToggleZoom),
    ),
    Operation::new(
        "pane split",
        "Split the focused pane and focus the new pane.",
        Side(Action::Split),
    ),
    Operation::new(
        "pane focus",
        "Focus a neighbor or cycle through panes.",
        Focus,
    ),
    Operation::new(
        "pane resize",
        "Resize the focused pane one step.",
        Side(Action::Resize),
    ),
    Operation::new(
        "pane swap",
        "Exchange the focused pane with its neighbor.",
        Side(Action::Swap),
    ),
    Operation::new(
        "pane move",
        "Move the focused pane to the edge.",
        Side(Action::MoveToEdge),
    ),
];

pub fn parse(line: &str) -> Option<Command> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.contains(['\n', '\r']) {
        return None;
    }
    let mut words = line.split_ascii_whitespace();
    let first = words.next()?;
    let second = words.next();
    let arg = words.next();
    if words.next().is_some() {
        return None;
    }
    if first == "list" && second.is_none() {
        return Some(Command::Status);
    }
    OPERATIONS
        .iter()
        .find(|op| {
            let mut verb = op.verb.split_ascii_whitespace();
            verb.next() == Some(first) && verb.next() == second
        })?
        .bind(arg)
}
