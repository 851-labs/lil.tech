//! Palette IDs are the same command lines that the host passes to control::execute.

use lil_session::Session;

use crate::commands::{SHORTCUTS, chord};
use crate::palette::{Entry, Palette};

pub fn open(session: &Session, rows: usize) -> Palette<String> {
    Palette::new(entries(session), rows)
}

pub fn entries(session: &Session) -> Vec<Entry<String>> {
    let mut entries: Vec<_> = SHORTCUTS
        .iter()
        .enumerate()
        .map(|(i, &(mods, key, id, label))| {
            Entry::new(i as u32 + 1, id.to_owned(), label, chord(mods, key))
        })
        .collect();
    // Reserve the first IDs for fixed shortcuts. A tab's option ID follows
    // the tab across reorders and palette openings, even if its chord changes.
    for (i, tab) in session.workspace().tab_ids().into_iter().enumerate() {
        let shortcut = if i < 9 {
            format!("⌘{}", i + 1)
        } else {
            String::new()
        };
        let Some(option_id) = tab.0.checked_add(SHORTCUTS.len() as u32) else {
            continue; // Never reuse an ID if the native option space is exhausted.
        };
        entries.push(Entry::new(
            option_id,
            format!("tab select {}", tab.0),
            format!("select tab {}", tab.0),
            shortcut,
        ));
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_session::control::execute;
    use std::time::Duration;

    #[test]
    fn every_shown_shortcut_dispatches_its_row() {
        use lil_session::{catalog, control};
        for &(mods, key, line, _) in SHORTCUTS {
            let Some(control::Command::Run(action)) = catalog::parse(line) else {
                panic!("{line}")
            };
            assert_eq!(
                crate::commands::key_command(key as u32, mods),
                Some(crate::commands::Command::Workspace(action)),
                "{line}"
            );
        }
    }

    #[test]
    fn all_entries_are_individual_workspace_commands() {
        let palette = open(&Session::default(), usize::MAX);
        let mut ids = std::collections::HashSet::new();
        for (_, row, _) in palette.visible() {
            assert!(ids.insert(&row.id));
            let reply = execute(&mut Session::default(), Duration::ZERO, &row.id);
            assert!(reply.starts_with(r#"{"ok":true,"#), "{} → {reply}", row.id);
        }
    }

    #[test]
    fn live_tab_ids_keep_positional_shortcuts_after_a_reorder_and_close() {
        let mut s = Session::default();
        for _ in 0..10 {
            execute(&mut s, Duration::ZERO, "tab new");
        }
        execute(&mut s, Duration::ZERO, "tab close");
        execute(&mut s, Duration::ZERO, "tab move left");
        let mut p = open(&s, 12);
        p.set_query("select tab");
        assert_eq!(p.len(), 10);
        let (_, ninth, _) = p.visible().nth(8).unwrap();
        assert_eq!(ninth.shortcut, "⌘9");
        assert_eq!(ninth.id, "tab select 10");
        assert_eq!(p.visible().last().unwrap().1.shortcut, "");
        execute(&mut s, Duration::ZERO, "tab select 1");
        execute(&mut s, Duration::ZERO, &ninth.id);
        assert_eq!(s.selection().active_tab.0, 10);
    }
}
