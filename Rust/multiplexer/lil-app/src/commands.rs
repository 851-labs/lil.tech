//! Shortcuts for workspace actions and the two commands local to the window.

#[cfg(test)]
use lil_layout::Direction::{Down, Left, Right, Up};
use lil_session::Action;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Workspace(Action),
    ToggleSlowMotion,
    PlayDemo,
}

// The native window sends just these four modifier bits.
pub const CMD: u32 = 1;
pub const SHIFT: u32 = 2;
const ALT: u32 = 4;
const CTRL: u32 = 8;

const CMD_SHIFT: u32 = CMD | SHIFT;
const CMD_ALT: u32 = CMD | ALT;
const CMD_ALT_SHIFT: u32 = CMD | ALT | SHIFT;
const CMD_CTRL: u32 = CMD | CTRL;
const CMD_CTRL_SHIFT: u32 = CMD | CTRL | SHIFT;
const CTRL_SHIFT: u32 = CTRL | SHIFT;

// A shortcut points at the same command the CLI would submit. The palette
// derives the displayed chord from these exact key and modifier values.
pub const SHORTCUTS: &[(u32, char, &str, &str)] = &[
    (CMD, 't', "tab new", "new tab"),
    (CMD, 'd', "pane split right", "split pane right"),
    (CMD_SHIFT, 'd', "pane split down", "split pane down"),
    (CMD_ALT, 'd', "pane split left", "split pane left"),
    (CMD_ALT_SHIFT, 'd', "pane split up", "split pane up"),
    (CMD_SHIFT, '\r', "pane zoom", "toggle pane zoom"),
    (CMD, 'w', "pane close", "close pane"),
    (CMD_SHIFT, 'w', "tab close", "close tab"),
    (CMD_SHIFT, ']', "tab next", "next tab"),
    (CMD_SHIFT, '[', "tab prev", "previous tab"),
    (CMD_ALT_SHIFT, '\u{f702}', "tab move left", "move tab left"),
    (
        CMD_ALT_SHIFT,
        '\u{f703}',
        "tab move right",
        "move tab right",
    ),
    (CMD, ']', "pane focus next", "focus next pane"),
    (CMD, '[', "pane focus prev", "focus previous pane"),
    (CMD_ALT, '\u{f702}', "pane focus left", "focus pane left"),
    (CMD_ALT, '\u{f703}', "pane focus right", "focus pane right"),
    (CMD_ALT, '\u{f700}', "pane focus up", "focus pane up"),
    (CMD_ALT, '\u{f701}', "pane focus down", "focus pane down"),
    (CMD_CTRL, '\u{f702}', "pane resize left", "resize pane left"),
    (
        CMD_CTRL,
        '\u{f703}',
        "pane resize right",
        "resize pane right",
    ),
    (CMD_CTRL, '\u{f700}', "pane resize up", "resize pane up"),
    (CMD_CTRL, '\u{f701}', "pane resize down", "resize pane down"),
    (CMD_SHIFT, '\u{f702}', "pane swap left", "swap pane left"),
    (CMD_SHIFT, '\u{f703}', "pane swap right", "swap pane right"),
    (CMD_SHIFT, '\u{f700}', "pane swap up", "swap pane up"),
    (CMD_SHIFT, '\u{f701}', "pane swap down", "swap pane down"),
    (
        CMD_CTRL_SHIFT,
        '\u{f702}',
        "pane move left",
        "move pane to left edge",
    ),
    (
        CMD_CTRL_SHIFT,
        '\u{f703}',
        "pane move right",
        "move pane to right edge",
    ),
    (
        CMD_CTRL_SHIFT,
        '\u{f700}',
        "pane move up",
        "move pane to top edge",
    ),
    (
        CMD_CTRL_SHIFT,
        '\u{f701}',
        "pane move down",
        "move pane to bottom edge",
    ),
];

pub fn chord(modifiers: u32, key: char) -> String {
    let mut keys = String::new();
    for (mask, symbol) in [(CTRL, '⌃'), (ALT, '⌥'), (SHIFT, '⇧'), (CMD, '⌘')] {
        if modifiers & mask != 0 {
            keys.push(symbol);
        }
    }
    keys.push(match key {
        '\u{f700}' => '↑',
        '\u{f701}' => '↓',
        '\u{f702}' => '←',
        '\u{f703}' => '→',
        '\r' => '↩',
        c => c.to_ascii_uppercase(),
    });
    keys
}

/// Translate the first lowercase UTF-16 unit of an AppKit key event.
/// Unbound combinations pass through to the window's other key handlers.
pub fn key_command(key: u32, modifiers: u32) -> Option<Command> {
    // Depending on how the window reads the event, Shift may already
    // be reflected in the character. U+0019 is AppKit's backtab.
    let (key, modifiers) = match char::from_u32(key)? {
        '{' => ('[', modifiers | SHIFT),
        '}' => (']', modifiers | SHIFT),
        '\u{19}' => ('\t', modifiers | SHIFT),
        key => (key, modifiers),
    };

    let (key, modifiers) = match (modifiers, key) {
        (CTRL, '\t') => (']', CMD_SHIFT),
        (CTRL_SHIFT, '\t') => ('[', CMD_SHIFT),
        (CMD, '1'..='9') => {
            return Some(Command::Workspace(Action::GoToTab(
                key as usize - '1' as usize,
            )));
        }
        (CMD_SHIFT, 'm') => return Some(Command::ToggleSlowMotion),
        (CMD_SHIFT, 'p') => return Some(Command::PlayDemo),
        _ => (key, modifiers),
    };
    let (_, _, line, _) = SHORTCUTS
        .iter()
        .find(|(mods, k, _, _)| *mods == modifiers && *k == key)?;
    match lil_session::catalog::parse(line)? {
        lil_session::control::Command::Run(action) => Some(Command::Workspace(action)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::Workspace;

    #[test]
    fn pane_tab_and_window_commands_use_the_native_modifier_bits() {
        for (key, modifiers, command) in [
            ('d', 1, Workspace(Action::Split(Right))),
            ('d', 3, Workspace(Action::Split(Down))),
            ('d', 5, Workspace(Action::Split(Left))),
            ('d', 7, Workspace(Action::Split(Up))),
            ('w', 1, Workspace(Action::ClosePane)),
            ('w', 3, Workspace(Action::CloseTab)),
            ('t', 1, Workspace(Action::NewTab)),
            ('\r', 3, Workspace(Action::ToggleZoom)),
            ('m', 3, Command::ToggleSlowMotion),
            ('p', 3, Command::PlayDemo),
        ] {
            assert_eq!(key_command(key as u32, modifiers), Some(command));
        }
    }

    #[test]
    fn arrows_keep_their_direction_in_every_pane_operation() {
        for (key, direction) in [
            (0xf700, Up),
            (0xf701, Down),
            (0xf702, Left),
            (0xf703, Right),
        ] {
            for (modifiers, action) in [
                (5, Action::Focus(direction)),
                (9, Action::Resize(direction)),
                (3, Action::Swap(direction)),
                (11, Action::MoveToEdge(direction)),
            ] {
                assert_eq!(key_command(key, modifiers), Some(Workspace(action)));
            }
        }
        for (key, forward) in [(0xf702, false), (0xf703, true)] {
            assert_eq!(
                key_command(key, 7),
                Some(Workspace(Action::MoveTab { forward }))
            );
        }
    }

    #[test]
    fn brackets_cycle_panes_and_shifted_brackets_or_control_tab_cycle_tabs() {
        for (bracket, brace, forward) in [(']', '}', true), ('[', '{', false)] {
            assert_eq!(
                key_command(bracket as u32, CMD),
                Some(Workspace(Action::FocusNext { forward }))
            );
            let tab = Some(Workspace(Action::NextTab { forward }));
            assert_eq!(key_command(bracket as u32, CMD | SHIFT), tab);
            assert_eq!(key_command(brace as u32, CMD), tab);
            assert_eq!(key_command(brace as u32, CMD | SHIFT), tab);
            assert_eq!(key_command(9, if forward { 8 } else { 10 }), tab);
        }
        let previous = Some(Workspace(Action::NextTab { forward: false }));
        assert_eq!(key_command(0x19, CTRL | SHIFT), previous);
        assert_eq!(key_command(0x19, CTRL), previous);
    }

    #[test]
    fn tab_numbers_are_one_based() {
        for (index, key) in ('1'..='9').enumerate() {
            assert_eq!(
                key_command(key as u32, CMD),
                Some(Workspace(Action::GoToTab(index)))
            );
        }
        assert_eq!(key_command('0' as u32, CMD), None);
    }

    #[test]
    fn unbound_keys_and_extra_modifiers_pass_through() {
        assert_eq!(key_command('d' as u32, 0), None);
        assert_eq!(key_command('d' as u32, CMD | CTRL), None);
        assert_eq!(key_command('w' as u32, CMD | SHIFT | ALT), None);
        assert_eq!(key_command(0xf700, CMD | SHIFT | ALT), None);
        assert_eq!(key_command(0xf702, CMD | CTRL | ALT | SHIFT), None);
        assert_eq!(key_command(9, CMD | CTRL), None);
        assert_eq!(key_command('d' as u32, CMD | 16), None);
        assert_eq!(key_command('q' as u32, CMD), None);
        assert_eq!(key_command(0xd800, CMD), None);
        assert_eq!(key_command(u32::MAX, CMD), None);
    }
}
