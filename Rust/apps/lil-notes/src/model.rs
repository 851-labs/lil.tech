//! In-memory notes. Text is returned only by an explicit read. IDs keep their
//! meaning when new notes are inserted or pinned notes move in the list.

#[cfg(test)]
#[path = "model/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    New,
    Previous,
    Next,
    Select(u32),
    Pin,
    Read,
    Replace,
}

/// A snapshot of the selected note. Pass both numbers back to replace it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Note<'a> {
    pub id: u32,
    pub revision: u64,
    pub text: &'a str,
}

pub(crate) struct Entry {
    pub id: u32,
    pub text: String,
    pub pinned: bool,
    revision: u64,
    // Only external replacements should reset the native editor's contents.
    pub editor_version: u64,
}

impl Entry {
    fn new(id: u32, text: &str) -> Self {
        Self {
            id,
            text: text.into(),
            pinned: false,
            revision: 0,
            editor_version: 0,
        }
    }

    pub fn editor_id(&self) -> u32 {
        100 + 2 * self.id
    }

    fn write(&mut self, text: String, external: bool) -> Result<u64, String> {
        if text.contains('\0') {
            return Err("A note cannot contain a null character.".into());
        }
        if self.text != text {
            self.revision = self.revision.checked_add(1).ok_or("No revisions left.")?;
            self.text = text;
            if external {
                self.editor_version = self.revision;
            }
        }
        Ok(self.revision)
    }
}

pub struct Notes {
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected: usize,
    pub(crate) scroll: Option<f32>,
    pub(crate) focus: Option<u32>,
}

impl Default for Notes {
    fn default() -> Self {
        let examples = [
            "Photo walk\n\nMeet at the clock tower at nine.\nTake the ferry across the inlet.\n\nShots to look for\n•  Blue nets drying on the rail\n•  Fog beneath the bridge\n•  The bakery window\n\nPick up the prints on the way home.",
            "Market list\n\nPeaches, mint and a loaf of rye\nA jar of honey for Jules\nTwo bunches of sweet peas",
            "Print room\n\nTry the warm white paper.\nThe ink takes longer to dry,\nbut the shadows look softer.\n\nAsk Rowan to keep the first proof.",
            "Songs for the train\n\nQuiet Car\nPaper Tickets\nThe Long Way North\nWindows Open",
        ];
        Self {
            entries: examples
                .iter()
                .enumerate()
                .map(|(i, text)| Entry::new(i as u32 + 1, text))
                .collect(),
            selected: 0,
            scroll: None,
            focus: None,
        }
    }
}

impl Notes {
    pub fn read(&self) -> Note<'_> {
        let entry = &self.entries[self.selected];
        Note {
            id: entry.id,
            revision: entry.revision,
            text: &entry.text,
        }
    }

    /// A switched note or a newer edit invalidates an agent's write.
    pub fn replace(&mut self, id: u32, revision: u64, text: String) -> Result<u64, String> {
        let entry = &mut self.entries[self.selected];
        if entry.id != id || entry.revision != revision {
            return Err("The note or revision changed. Read the selected note again.".into());
        }
        entry.write(text, true)
    }

    pub(crate) fn edit(&mut self, editor_id: u32, text: &str) -> bool {
        let entry = &mut self.entries[self.selected];
        editor_id == entry.editor_id()
            && entry.text != text
            && entry.write(text.into(), false).is_ok()
    }

    pub(crate) fn summary(&self) -> String {
        let note = self.read();
        format!(
            "notes={} selected={} revision={}",
            self.entries.len(),
            note.id,
            note.revision
        )
    }

    pub(crate) fn change(&mut self, action: Cmd) -> Result<(), String> {
        match action {
            Cmd::New => {
                let id = u32::try_from(self.entries.len() + 1).map_err(|_| "Too many notes.")?;
                if id > (u32::MAX - 101) / 2 {
                    return Err("Too many notes.".into());
                }
                self.selected = self.entries.partition_point(|entry| entry.pinned);
                self.entries.insert(self.selected, Entry::new(id, ""));
            }
            Cmd::Previous => {
                self.selected = (self.selected + self.entries.len() - 1) % self.entries.len()
            }
            Cmd::Next => self.selected = (self.selected + 1) % self.entries.len(),
            Cmd::Select(id) => {
                self.selected = self
                    .entries
                    .iter()
                    .position(|entry| entry.id == id)
                    .ok_or("No such note.")?;
            }
            Cmd::Pin => {
                let mut entry = self.entries.remove(self.selected);
                entry.pinned = !entry.pinned;
                self.selected = if entry.pinned {
                    0
                } else {
                    self.entries.partition_point(|entry| entry.pinned)
                };
                self.entries.insert(self.selected, entry);
            }
            Cmd::Read | Cmd::Replace => {
                return Err("This action requires an explicit request.".into());
            }
        }
        self.scroll = None;
        if !matches!(action, Cmd::Pin) {
            self.focus = Some(self.entries[self.selected].editor_id());
        }
        Ok(())
    }

    pub(crate) fn request(
        &mut self,
        action: Cmd,
        argument: Option<&str>,
    ) -> Result<String, String> {
        match (action, argument) {
            (Cmd::Read, None) => {
                let note = self.read();
                return Ok(format!("{} {} {}", note.id, note.revision, note.text));
            }
            (Cmd::Replace, Some(payload)) => {
                let mut parts = payload.splitn(3, ' ');
                let usage = "Expected ID REVISION content.";
                let id = parts.next().and_then(|s| s.parse().ok()).ok_or(usage)?;
                let revision = parts.next().and_then(|s| s.parse().ok()).ok_or(usage)?;
                self.replace(id, revision, parts.next().ok_or(usage)?.into())?;
            }
            (_, Some(_)) => return Err("Unexpected argument.".into()),
            _ => self.change(action)?,
        }
        Ok(self.summary())
    }
}
