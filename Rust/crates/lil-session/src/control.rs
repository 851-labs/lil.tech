//! One command per line for a caller that has already chosen the session.
//! The host handles transport and access to the workspace.

use std::time::Duration;

use lil_layout::{Direction, PaneId, TabId};

use crate::{Action, Session};

pub const USAGE: &str = "\
status | list | layout
tab select <id> | tab new | tab close | tab next | tab prev | tab move left|right
pane select <id> | pane close | pane zoom | pane focus next|prev
pane split|focus|resize|swap|move left|right|up|down";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Status,
    Layout,
    Select(TabId),
    Focus(PaneId),
    Run(Action),
}

pub fn parse(line: &str) -> Option<Command> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.contains(['\r', '\n']) {
        return None;
    }
    // No command takes more than three words. Keep a fourth to catch extra input.
    let words: Vec<_> = line.split_ascii_whitespace().take(4).collect();
    let action = match words.as_slice() {
        ["status" | "list"] => return Some(Command::Status),
        ["layout"] => return Some(Command::Layout),
        [kind @ ("tab" | "pane"), "select", id] if id.bytes().all(|b| b.is_ascii_digit()) => {
            let id = id.parse::<std::num::NonZeroU32>().ok()?.get();
            return Some(if *kind == "tab" {
                Command::Select(TabId(id))
            } else {
                Command::Focus(PaneId(id))
            });
        }
        ["tab", "new"] => Action::NewTab,
        ["tab", "close"] => Action::CloseTab,
        ["tab", step @ ("next" | "prev")] => Action::NextTab {
            forward: *step == "next",
        },
        ["tab", "move", side @ ("left" | "right")] => Action::MoveTab {
            forward: *side == "right",
        },
        ["pane", "close"] => Action::ClosePane,
        ["pane", "zoom"] => Action::ToggleZoom,
        ["pane", "focus", step @ ("next" | "prev")] => Action::FocusNext {
            forward: *step == "next",
        },
        ["pane", operation, side] => {
            let direction = match *side {
                "left" => Direction::Left,
                "right" => Direction::Right,
                "up" => Direction::Up,
                "down" => Direction::Down,
                _ => return None,
            };
            match *operation {
                "split" => Action::Split(direction),
                "focus" => Action::Focus(direction),
                "resize" => Action::Resize(direction),
                "swap" => Action::Swap(direction),
                "move" => Action::MoveToEdge(direction),
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(Command::Run(action))
}

fn ids(values: impl Iterator<Item = u32>) -> String {
    values
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Returns one JSON object without a line ending. Status reads never step motion.
/// Replies contain only fixed text, numbers and booleans. Never echo input.
pub fn execute(session: &mut Session, at: Duration, line: &str) -> String {
    handle(session, at, line).json
}

/// Reading status or rejecting a request should leave an idle window asleep.
pub struct Reply {
    pub json: String,
    pub redraw: bool,
}

pub fn handle(session: &mut Session, at: Duration, line: &str) -> Reply {
    let command = parse(line);
    match apply(session, at, command) {
        Ok(json) => Reply {
            json,
            redraw: !matches!(command, Some(Command::Status | Command::Layout)),
        },
        Err(json) => Reply {
            json,
            redraw: false,
        },
    }
}

fn apply(session: &mut Session, at: Duration, command: Option<Command>) -> Result<String, String> {
    match command {
        Some(Command::Status) => {}
        Some(Command::Layout) => {}
        Some(Command::Run(action)) => session.dispatch(at, action),
        Some(Command::Focus(pane)) => {
            if !session.workspace().pane_ids().contains(&pane) {
                return Err(format!(r#"{{"ok":false,"error":"pane_gone","message":"pane {} is not in the active tab"}}"#, pane.0));
            }
            session.press_pane(at, pane);
        }
        Some(Command::Select(tab)) => {
            if let Err(error) = session.select_tab(at, tab) {
                return Err(format!(r#"{{"ok":false,"error":"tab_gone","message":"{error}"}}"#));
            }
        }
        None => return Err(r#"{"ok":false,"error":"invalid_command","message":"expected a single status, list, layout, tab or pane command"}"#.into()),
    }

    let workspace = session.workspace();
    let tabs = ids(workspace.tab_ids().into_iter().map(|tab| tab.0));
    let panes = ids(workspace.pane_ids().into_iter().map(|pane| pane.0));
    let selection = session.selection();
    let active = selection.active_tab.0;
    let focused = selection.focused_pane.0;
    let zoomed = workspace.is_zoomed();
    let mut layout = String::new();
    if command == Some(Command::Layout) {
        // IDs and window points are numbers. The response never interpolates user text.
        let rects = workspace
            .settled_panes()
            .into_iter()
            .map(|(id, rect)| {
                let [x, y, width, height] = rect.components();
                format!(
                    r#"{{"id":{},"x":{x},"y":{y},"width":{width},"height":{height}}}"#,
                    id.0
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        layout = format!(r#","layout":[{rects}]"#);
    }
    Ok(format!(
        r#"{{"ok":true,"tabs":[{tabs}],"active_tab":{active},"focused_pane":{focused},"panes":[{panes}],"zoomed":{zoomed}{layout}}}"#
    ))
}
