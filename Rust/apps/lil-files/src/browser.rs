use crate::folder::{Folder, Sort};
use lil_ui::{Rect, input::Drag, layout::VirtualList};
use std::path::PathBuf;
use std::time::Duration;

pub const ROW: f32 = 36.;
pub const FIRST_ID: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Select(u32),
    Jump(u32),
    Step(isize),
    Page(isize),
    Scroll(isize),
    First,
    Last,
    Sort(Sort),
    Folders,
    ShowAll,
    Filter,
    Reveal,
    Pin,
    Open,
    Back,
}

pub struct Browser {
    pub folder: Folder,
    pub list: VirtualList,
    pub viewport: Rect,
    pub drag: Drag,
    pub held: Option<u32>,
    pub focus: Option<u32>,
    pub last_click: Option<(u32, Duration)>,
    pub thumb_grab: Option<f32>,
    root: Option<PathBuf>,
    parents: Vec<(Folder, f64)>,
    next_id: u32,
}

impl Browser {
    pub fn new(root: Option<PathBuf>) -> Result<Self, String> {
        let root = root
            .map(|p| p.canonicalize().map_err(|_| "Folder unavailable"))
            .transpose()?;
        let folder = match &root {
            Some(path) => Folder::read(FIRST_ID, path, path)?,
            None => Folder::sample(FIRST_ID, "Studio archive", 100_000, true),
        };
        Ok(Self {
            list: VirtualList::new(Rect::default(), folder.len(), ROW),
            next_id: FIRST_ID + folder.count() as u32,
            folder,
            root,
            parents: vec![],
            viewport: Rect::default(),
            drag: Drag::default(),
            held: None,
            focus: None,
            last_click: None,
            thumb_grab: None,
        })
    }

    pub fn is_sample(&self) -> bool {
        self.root.is_none()
    }
    pub fn can_go_back(&self) -> bool {
        !self.parents.is_empty()
    }
    pub fn can_open(&self) -> bool {
        self.folder
            .active()
            .and_then(|id| self.folder.entry(id))
            .is_some_and(|e| e.folder())
    }

    pub fn resize(&mut self, viewport: Rect) {
        let keep_visible = self
            .folder
            .selected_row()
            .is_some_and(|i| self.list.visible(0).contains(&i));
        self.viewport = viewport;
        self.list.resize(viewport);
        if keep_visible {
            self.reveal();
        }
        self.thumb_grab = None;
    }

    pub fn rows(&self) -> impl ExactSizeIterator<Item = (u32, Rect)> + '_ {
        self.list.visible(1).map(|index| {
            (
                self.folder.id(index).unwrap(),
                self.list.row(index).unwrap(),
            )
        })
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<u32> {
        self.folder.id(self.list.hit_test(x, y)?)
    }

    fn reveal(&mut self) {
        if let Some(i) = self.folder.selected_row() {
            self.list.reveal(i);
        }
    }

    pub fn filter(&mut self, query: String, folders: bool) {
        self.folder.filter(query, folders);
        self.list.set_count(self.folder.len());
        self.list.set_offset(0.);
        self.reveal();
    }

    fn select(&mut self, row: usize) -> Result<(), String> {
        self.folder.selected = Some(self.folder.id(row).ok_or("No matching items")?);
        self.focus = self.folder.selected;
        self.list.reveal(row);
        Ok(())
    }

    fn step(&mut self, by: isize) -> Result<(), String> {
        let last = self.folder.len().saturating_sub(1);
        let row = match self.folder.selected_row() {
            Some(row) => row.saturating_add_signed(by).min(last),
            None if by < 0 => last,
            None => 0,
        };
        self.select(row)
    }

    fn open(&mut self) -> Result<(), String> {
        let id = self.folder.active().ok_or("No item selected")?;
        let entry = self
            .folder
            .entry(id)
            .filter(|e| e.folder())
            .ok_or("Choose a folder")?;
        let child = match (&self.root, &entry.child) {
            (Some(root), Some(path)) => Folder::read(self.next_id, path, root)?,
            (None, _) => Folder::sample(self.next_id, &entry.name, 48, false),
            _ => return Err("Folder unavailable".into()),
        };
        self.next_id += child.count() as u32;
        let prior = std::mem::replace(&mut self.folder, child);
        self.parents.push((prior, self.list.offset()));
        self.list.set_count(self.folder.len());
        self.list.set_offset(0.);
        Ok(())
    }

    pub fn apply(&mut self, command: Command) -> Result<(), String> {
        use Command::*;
        match command {
            First => self.select(0)?,
            Last => self.select(self.folder.len().saturating_sub(1))?,
            Step(by) => self.step(by)?,
            Page(sign) => self.step(sign * ((self.viewport.h / ROW) as isize - 1).max(1))?,
            Select(id) => self.select(self.folder.row(id).ok_or("Item unavailable")?)?,
            Jump(id) => {
                if !self.folder.pins.contains(&id) {
                    return Err("Pin unavailable".into());
                }
                if self.folder.row(id).is_none() {
                    self.filter(String::new(), false);
                }
                self.select(self.folder.row(id).unwrap())?;
            }
            Scroll(sign) => {
                self.list
                    .scroll_by(sign as f64 * f64::from(self.viewport.h));
            }
            Sort(key) => {
                self.folder.sort_by(key);
                self.reveal();
            }
            Folders => self.filter(self.folder.query.clone(), true),
            ShowAll => self.filter(String::new(), false),
            Filter => return Err("Supply a filter".into()),
            Reveal => {
                if self.folder.selected.is_none() {
                    return Err("No selection".into());
                }
                if self.folder.selected_row().is_none() {
                    self.filter(String::new(), false);
                }
                self.reveal();
                self.focus = self.folder.active();
            }
            Pin => {
                let id = self.folder.active().ok_or("No item selected")?;
                if self.folder.pins.contains(&id) {
                    self.folder.pins.retain(|&pin| pin != id);
                } else if !self.folder.pin(id) {
                    return Err("Unpin an item first".into());
                }
            }
            Open => {
                self.open()?;
                self.focus = self.folder.active();
            }
            Back => {
                let (parent, offset) = self.parents.pop().ok_or("Already at the root")?;
                self.folder = parent;
                self.list.set_count(self.folder.len());
                self.list.set_offset(offset);
                self.focus = self.folder.active();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_folders_build_only_visible_rows_and_one_neighbor_per_side() {
        let mut b = Browser::new(None).unwrap();
        b.resize(Rect::new(10., 120., 720., 450.));
        assert_eq!(b.folder.count(), 100_000);
        let count = |b: &Browser| b.rows().collect::<Vec<_>>().len();
        let first = count(&b);
        b.list.scroll_by(50_000. * 36. + 21.);
        let middle = count(&b);
        assert_eq!(b.hit(12., 120.), b.folder.id(50_000));
        assert!(!b.list.visible(0).contains(&0));
        assert_eq!(b.folder.active(), Some(FIRST_ID));
        b.apply(Command::Step(1)).unwrap();
        assert!(b.list.visible(0).contains(&1));
        b.apply(Command::Last).unwrap();
        let last = count(&b);
        assert_eq!((first, middle, last), (14, 16, 14));
        assert_eq!(b.list.visible(0).end, 100_000);
        let selected = b.folder.selected;
        b.resize(Rect::new(10., 120., 351.5, 145.5));
        assert!(b.list.visible(0).contains(&99_999));
        b.apply(Command::Sort(Sort::Size)).unwrap();
        assert_eq!(b.folder.selected, selected);
        assert!(
            b.list
                .visible(0)
                .contains(&b.folder.selected_row().unwrap())
        );
        b.apply(Command::Folders).unwrap();
        assert_eq!(b.folder.active(), None);
        b.apply(Command::Reveal).unwrap();
        assert_eq!(b.folder.active(), selected);
        assert!(
            b.list
                .visible(0)
                .contains(&b.folder.selected_row().unwrap())
        );
    }

    #[test]
    fn the_directory_option_reads_names_and_sizes_without_writing_or_following_links() {
        #[cfg(target_os = "wasi")]
        let root = PathBuf::from("/tmp/files-test");
        #[cfg(not(target_os = "wasi"))]
        let root = std::env::temp_dir().join(format!("files-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let child = root.join("Inside");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(child.join("note.txt"), "unchanged").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&child, root.join("Shortcut")).unwrap();
        let mut b = Browser::new(Some(root.clone())).unwrap();
        let id = b.folder.active().unwrap();
        b.apply(Command::Pin).unwrap();
        b.apply(Command::Open).unwrap();
        assert_eq!(b.folder.count(), 1);
        assert_ne!(b.folder.active(), Some(id));
        assert_eq!(b.folder.entry(b.folder.active().unwrap()).unwrap().bytes, 9);
        assert!(b.apply(Command::Open).is_err());
        b.apply(Command::Back).unwrap();
        assert_eq!(b.folder.active(), Some(id));
        assert_eq!(b.folder.pins, [id]);
        assert!(b.apply(Command::Back).is_err());
        #[cfg(unix)]
        {
            b.apply(Command::Last).unwrap();
            assert!(b.apply(Command::Open).is_err());
        }
        assert_eq!(std::fs::read(child.join("note.txt")).unwrap(), b"unchanged");
        std::fs::remove_dir_all(root).unwrap();
    }
}
