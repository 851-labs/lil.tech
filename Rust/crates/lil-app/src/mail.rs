//! A pane for four fictional emails. The filter can change while a reply is open.
//! Only an explicit --mail-filter path enables local Rust compilation.

use std::num::NonZeroU32;
use std::ops::Range;
use std::path::Path;

use lil_layout::PaneId;
use lil_macos::Paragraph;
use lil_macos::window::{self, Edit, TextField};
use lil_mail::{LiveFilter, MESSAGES};
use lil_scene::Rect;
use lil_session::control::Reply;

mod paint;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Status,
    Select,
    Rollback,
}

pub const OPERATIONS: &[Operation] = &[Operation::Status, Operation::Select, Operation::Rollback];

impl Operation {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Status => "mail status",
            Self::Select => "mail select",
            Self::Rollback => "mail rollback",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Status => "Read the filter revision and sample message IDs.",
            Self::Select => "Open a message by ID from the filtered inbox.",
            Self::Rollback => "Restore the previous filter result without editing the source.",
        }
    }

    pub fn takes_id(self) -> bool {
        self == Self::Select
    }
}

#[derive(Default)]
struct Letter {
    draft: String,
    scroll: f32,
    highlight: Option<Range<usize>>,
}

#[derive(Default)]
struct Targets {
    rows: Vec<(u8, Rect)>,
    title: Rect,
    body: Rect,
    reply: Option<Rect>,
    reload: Option<Rect>,
    rollback: Option<Rect>,
}

pub struct Mail {
    pub pane: PaneId,
    selected: u8,
    letters: [Letter; MESSAGES.len()],
    paragraph: Option<Paragraph>,
    targets: Targets,
    filter: LiveFilter,
    watching: bool,
}

impl Mail {
    pub fn new(pane: PaneId, source: Option<&Path>) -> Self {
        Self {
            pane,
            selected: 4,
            letters: Default::default(),
            paragraph: None,
            targets: Targets::default(),
            filter: LiveFilter::new(source, window::wake),
            watching: false,
        }
    }

    fn index(&self) -> usize {
        usize::from(self.selected - 1)
    }

    pub fn start(&mut self) {
        if let Some(path) = self.filter.path() {
            self.watching = window::watch(path);
            if !self.watching {
                eprintln!("lil: cannot watch {}. Use ⌘R to reload.", path.display());
            }
            self.reload();
        }
    }

    pub fn reload(&mut self) -> bool {
        let changed = self.filter.reload();
        if let Some(error) = self.filter.current().last_error() {
            eprintln!("lil: {error}");
        }
        changed
    }

    /// Stop reading source as soon as the pane closes. Let any in-flight
    /// worker finish outside the event loop before retiring the app.
    pub fn stop(&mut self) -> bool {
        if std::mem::take(&mut self.watching) {
            window::unwatch();
        }
        !self.filter.current().pending()
    }

    pub fn finish(&mut self, live: bool) -> bool {
        if !self.filter.poll(live) {
            return false;
        }
        if let Some(error) = self.filter.current().last_error() {
            eprintln!("lil: {error}");
        }
        true
    }

    pub fn rollback(&mut self) -> bool {
        self.filter.rollback()
    }

    fn select(&mut self, id: u8) -> bool {
        if !self.filter.current().ids().contains(&id) {
            return false;
        }
        if id != self.selected {
            self.selected = id;
            self.paragraph = None;
            self.targets.reply = None;
        }
        true
    }

    fn status(&self) -> String {
        let f = self.filter.current();
        format!(
            r#"{{"ok":true,"revision":{},"pending":{},"failed":{},"ids":{:?},"selected":{},"can_rollback":{}}}"#,
            f.revision(),
            f.pending(),
            f.last_error().is_some(),
            f.ids(),
            self.selected,
            f.can_rollback()
        )
    }

    /// Never return draft text, source paths or compiler output to a socket.
    pub fn command(&mut self, line: &str) -> Reply {
        let words: Vec<_> = line.split_whitespace().collect();
        let operation = OPERATIONS.iter().find(|op| {
            words.len() == 2 + usize::from(op.takes_id())
                && op.verb().split_whitespace().eq(words[..2].iter().copied())
        });
        let (ok, redraw) = match operation {
            Some(Operation::Status) => (true, false),
            Some(Operation::Select) => {
                let id = words[2];
                (
                    id.bytes().all(|b| b.is_ascii_digit())
                        && id.parse().is_ok_and(|id| self.select(id)),
                    true,
                )
            }
            Some(Operation::Rollback) => (self.rollback(), true),
            _ => (false, false),
        };
        Reply {
            json: if ok {
                self.status()
            } else {
                r#"{"ok":false,"error":"mail_action_unavailable"}"#.into()
            },
            redraw: ok && redraw,
        }
    }

    pub fn field(&self) -> Option<TextField<'_>> {
        Some(TextField {
            // ID 1 is the command palette. A different letter gets its own draft.
            id: NonZeroU32::new(1 + u32::from(self.selected))?,
            bounds: self.targets.reply?,
            initial: &self.letters[self.index()].draft,
            placeholder: "Write a reply…",
        })
    }

    pub fn edit(&mut self, action: Edit, text: String) {
        let i = self.index();
        self.letters[i].draft = text;
        if matches!(action, Edit::Up | Edit::Down) {
            let ids = self.filter.current().ids();
            let pos = ids.iter().position(|&id| id == self.selected);
            let to = match (pos, action) {
                (Some(i), Edit::Up) => i.saturating_sub(1),
                (Some(i), Edit::Down) => i + 1,
                _ => 0,
            };
            if let Some(&id) = ids.get(to) {
                self.select(id);
            }
        }
    }

    pub fn press(&mut self, x: f32, y: f32) -> bool {
        let hit = |r: Rect| r.contains(x, y);
        if self.targets.rollback.is_some_and(hit) {
            return self.rollback();
        }
        if self.targets.reload.is_some_and(hit) {
            return self.reload();
        }
        if let Some(&(id, _)) = self.targets.rows.iter().find(|(_, r)| hit(*r)) {
            return self.select(id);
        }
        let body = self.targets.body;
        let i = self.index();
        if hit(body)
            && let Some(paragraph) = &self.paragraph
        {
            let letter = &mut self.letters[i];
            letter.highlight = word_at(paragraph, x - body.x, y - body.y + letter.scroll);
            return true;
        }
        false
    }

    pub fn scroll(&mut self, x: f32, y: f32, delta: f32) -> bool {
        let body = self.targets.body;
        let Some(text) = self.paragraph.as_ref().filter(|_| body.contains(x, y)) else {
            return false;
        };
        let i = self.index();
        let scroll = &mut self.letters[i].scroll;
        let before = *scroll;
        *scroll = (before + delta).clamp(0., (text.height() - body.h).max(0.));
        before != *scroll
    }
}

// The nearest insertion point can lie on either edge of a word. Test the
// actual highlight as well so clicking empty space never selects the last word.
fn word_at(text: &Paragraph, x: f32, y: f32) -> Option<Range<usize>> {
    let at = text.hit_test(x, y)?;
    let mut start = 0;
    for word in text.text().split(char::is_whitespace) {
        start += text.text()[start..].find(word)?;
        let end = start + word.len();
        if start <= at
            && at <= end
            && text
                .range_bounds(start..end)
                .iter()
                .any(|r| r.contains(x, y))
        {
            return Some(start..end);
        }
        start = end;
    }
    None
}
