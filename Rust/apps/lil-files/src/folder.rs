//! An immutable collection of entries. Sorting and filtering only rearrange IDs.

use std::fs;
use std::path::{Path, PathBuf};

pub const PIN_LIMIT: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Kind,
    Size,
}

pub struct Entry {
    pub name: String,
    pub kind: &'static str,
    pub bytes: u64,
    pub child: Option<PathBuf>,
    key: String,
    row: Option<usize>,
}

impl Entry {
    fn new(name: String, kind: &'static str, bytes: u64) -> Self {
        let key = name.to_lowercase();
        Self {
            name,
            kind,
            bytes,
            child: None,
            key,
            row: None,
        }
    }

    fn file(name: String, bytes: u64) -> Self {
        let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
        let kind = match extension.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "heic" | "gif" | "svg" | "webp" => "Image",
            "mp3" | "flac" | "wav" | "aiff" | "m4a" => "Audio",
            "mov" | "mp4" | "mkv" | "webm" => "Video",
            "md" | "txt" | "rtf" => "Text",
            "csv" | "xlsx" | "numbers" => "Table",
            "pdf" => "PDF",
            "tar" | "gz" | "zip" => "Archive",
            _ => "File",
        };
        Self::new(name, kind, bytes)
    }

    pub fn folder(&self) -> bool {
        self.kind == "Folder"
    }
}

pub struct Folder {
    pub title: String,
    pub query: String,
    pub folders_only: bool,
    pub sort: Sort,
    pub descending: bool,
    pub selected: Option<u32>,
    pub pins: Vec<u32>,
    base: u32,
    entries: Vec<Entry>,
    order: Vec<u32>,
    shown: Vec<u32>,
}

impl Folder {
    fn new(title: String, base: u32, entries: Vec<Entry>) -> Self {
        let mut folder = Self {
            title,
            base,
            query: String::new(),
            folders_only: false,
            sort: Sort::Name,
            descending: false,
            selected: None,
            pins: Vec::new(),
            order: (base..base + entries.len() as u32).collect(),
            entries,
            shown: Vec::new(),
        };
        folder.reorder();
        folder.selected = folder.shown.first().copied();
        folder
    }

    /// Generated names and sizes. Starting the app this way never enumerates a real folder.
    pub fn sample(base: u32, title: &str, count: usize, include_folders: bool) -> Self {
        let mut entries = Vec::with_capacity(count);
        if include_folders {
            for name in [
                "Brand assets",
                "Field recordings",
                "Photography",
                "Sketchbooks",
            ] {
                entries.push(Entry::new(name.into(), "Folder", 0));
            }
        }
        let names = [
            "April budget.csv",
            "Atlas cover.jpg",
            "Blue hour.wav",
            "Campaign brief.pdf",
            "Contact sheet.png",
            "Edit notes.md",
            "Fern study.jpg",
            "Field guide.pdf",
            "Garden cut.mov",
            "Interview.wav",
            "Launch plan.txt",
            "Lookbook.pdf",
            "North coast.png",
            "Opening titles.mov",
            "Palette.svg",
            "Presentation.zip",
        ];
        while entries.len() < count {
            let n = entries.len() - if include_folders { 4 } else { 0 };
            let name = names[n % names.len()];
            let label = if n < names.len() {
                name.to_owned()
            } else {
                format!("Studio {:05} · {name}", n / names.len())
            };
            let bytes = (n as u64 * 791_927 + 38_632) % 18_240_000;
            entries.push(Entry::file(label, bytes));
        }
        entries.truncate(count);
        Self::new(title.to_owned(), base, entries)
    }

    /// Read one level. Keep OS paths separate from display names and never follow
    /// a link in a listing. Only an explicitly chosen root can reach this code.
    pub fn read(base: u32, path: &Path, root: &Path) -> Result<Self, String> {
        let canonical = path.canonicalize().map_err(|_| "Folder unavailable")?;
        if canonical != path || !canonical.starts_with(root) {
            return Err("Folder outside the chosen directory".into());
        }
        let mut entries = Vec::new();
        for file in fs::read_dir(path).map_err(|_| "Cannot open folder")? {
            let file = file.map_err(|_| "Cannot read folder")?;
            let Ok(meta) = file.metadata() else { continue };
            let name = display(&file.file_name());
            let entry = if meta.is_dir() {
                let mut entry = Entry::new(name, "Folder", 0);
                entry.child = Some(file.path());
                entry
            } else if meta.is_file() {
                Entry::file(name, meta.len())
            } else {
                Entry::new(name, if meta.is_symlink() { "Link" } else { "Other" }, 0)
            };
            entries.push(entry);
        }
        if entries.len() > (u32::MAX / 2).saturating_sub(base) as usize {
            return Err("Too many items".into());
        }
        let title = path.file_name().map(display).unwrap_or_else(|| "/".into());
        Ok(Self::new(title, base, entries))
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn id(&self, row: usize) -> Option<u32> {
        self.shown.get(row).copied()
    }

    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.entries.get(id.checked_sub(self.base)? as usize)
    }

    pub fn row(&self, id: u32) -> Option<usize> {
        self.entry(id)?.row
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.row(self.selected?)
    }

    pub fn active(&self) -> Option<u32> {
        self.selected_row().and(self.selected)
    }

    pub fn sort_by(&mut self, sort: Sort) {
        self.descending = self.sort == sort && !self.descending;
        self.sort = sort;
        self.reorder();
    }

    fn reorder(&mut self) {
        let entry = |id: &u32| &self.entries[(*id - self.base) as usize];
        self.order.sort_unstable_by(|a, b| {
            let (l, r) = (entry(a), entry(b));
            let order = match self.sort {
                Sort::Name => l.key.cmp(&r.key),
                Sort::Kind => l.kind.cmp(r.kind),
                Sort::Size => l.bytes.cmp(&r.bytes),
            }
            .then_with(|| l.name.cmp(&r.name))
            .then_with(|| a.cmp(b));
            r.folder().cmp(&l.folder()).then(if self.descending {
                order.reverse()
            } else {
                order
            })
        });
        self.filter(self.query.clone(), self.folders_only);
    }

    pub fn filter(&mut self, query: String, folders_only: bool) {
        let key = query.to_lowercase();
        self.query = query;
        self.folders_only = folders_only;
        self.shown.clear();
        for &id in &self.order {
            let file = &mut self.entries[(id - self.base) as usize];
            file.row = if (!folders_only || file.folder()) && file.key.contains(&key) {
                let row = self.shown.len();
                self.shown.push(id);
                Some(row)
            } else {
                None
            };
        }
    }

    pub fn pin(&mut self, id: u32) -> bool {
        if self.row(id).is_none() || self.pins.len() >= PIN_LIMIT || self.pins.contains(&id) {
            return false;
        }
        self.pins.push(id);
        true
    }
}

fn display(name: &std::ffi::OsStr) -> String {
    name.to_string_lossy().replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_survives_sort_filter_and_a_hidden_selection() {
        let mut f = Folder::sample(101, "Sample", 100_123, true);
        assert_eq!(f.count(), 100_123);
        let id = f.id(7).unwrap();
        f.selected = Some(id);
        let name = f.entry(id).unwrap().name.clone();
        f.sort_by(Sort::Size);
        assert_eq!(f.id(f.selected_row().unwrap()), Some(id));
        f.filter(name.to_uppercase(), false);
        assert_eq!(f.active(), Some(id));
        f.filter(String::new(), true);
        assert_eq!(f.active(), None);
        assert_eq!(f.selected, Some(id));
        f.sort_by(Sort::Kind);
        f.filter(String::new(), false);
        assert_eq!(f.active(), Some(id));
        assert_eq!(f.entry(id).unwrap().name, name);
    }

    #[test]
    fn pins_do_not_choose_a_different_item_as_the_view_changes() {
        let mut f = Folder::sample(10, "Sample", 20, true);
        assert!(!f.pin(9));
        assert!(f.pin(15));
        assert!(!f.pin(15));
        f.sort_by(Sort::Name);
        f.filter("absent".into(), false);
        assert_eq!(f.pins, [15]);
        assert_eq!(f.len(), 0);
        assert!(!f.pin(10));
    }
}
