//! Shortcuts for workspace actions and the two commands local to the window.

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

    let action = match (modifiers, key) {
        (CMD, 'd') => Action::Split(Right),
        (CMD_SHIFT, 'd') => Action::Split(Down),
        (CMD_ALT, 'd') => Action::Split(Left),
        (CMD_ALT_SHIFT, 'd') => Action::Split(Up),
        (CMD, 'w') => Action::ClosePane,
        (CMD, ']') => Action::FocusNext { forward: true },
        (CMD, '[') => Action::FocusNext { forward: false },
        (CMD_SHIFT, '\r') => Action::ToggleZoom,

        (CMD, 't') => Action::NewTab,
        (CMD_SHIFT, 'w') => Action::CloseTab,
        (CMD_SHIFT, ']') | (CTRL, '\t') => Action::NextTab { forward: true },
        (CMD_SHIFT, '[') | (CTRL_SHIFT, '\t') => Action::NextTab { forward: false },
        (CMD, '1'..='9') => Action::GoToTab(key as usize - '1' as usize),

        (CMD_SHIFT, 'm') => return Some(Command::ToggleSlowMotion),
        (CMD_SHIFT, 'p') => return Some(Command::PlayDemo),

        _ => {
            let direction = match key {
                '\u{f700}' => Up,
                '\u{f701}' => Down,
                '\u{f702}' => Left,
                '\u{f703}' => Right,
                _ => return None,
            };
            match (modifiers, direction) {
                (CMD_ALT, _) => Action::Focus(direction),
                (CMD_CTRL, _) => Action::Resize(direction),
                (CMD_SHIFT, _) => Action::Swap(direction),
                (CMD_CTRL_SHIFT, _) => Action::MoveToEdge(direction),
                (CMD_ALT_SHIFT, Left) => Action::MoveTab { forward: false },
                (CMD_ALT_SHIFT, Right) => Action::MoveTab { forward: true },
                _ => return None,
            }
        }
    };
    Some(Command::Workspace(action))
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
