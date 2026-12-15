//! Filter and navigate a list of commands. The caller owns what each ID means.

pub struct Entry<Id> {
    pub id: Id,
    option_id: u32,
    pub label: String,
    pub shortcut: String,
}

impl<Id> Entry<Id> {
    pub fn new(
        option_id: u32,
        id: Id,
        label: impl Into<String>,
        shortcut: impl Into<String>,
    ) -> Self {
        Self {
            id,
            option_id,
            label: label.into(),
            shortcut: shortcut.into(),
        }
    }
}

pub struct Palette<Id> {
    entries: Vec<Entry<Id>>,
    query: String,
    matches: Vec<usize>,
    selected: usize,
    offset: usize,
    rows: usize,
}

impl<Id> Palette<Id> {
    pub fn new(entries: Vec<Entry<Id>>, rows: usize) -> Self {
        Self {
            matches: (0..entries.len()).collect(),
            entries,
            query: String::new(),
            selected: 0,
            offset: 0,
            rows: rows.max(1),
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// Match all words in any order. Prefer exact labels, then phrases at
    /// the start, whole words and word prefixes. Ties keep the caller's original order.
    pub fn set_query(&mut self, query: impl Into<String>) {
        let query = query.into();
        if self.query == query {
            return;
        }
        self.query = query;
        self.selected = 0;
        self.offset = 0;
        self.filter();
    }

    /// Keep the current command in view when entries move or disappear.
    pub fn replace(&mut self, entries: Vec<Entry<Id>>) {
        let selected = self.selected().map(|e| e.option_id);
        self.entries = entries;
        self.filter();
        self.selected = self
            .matches
            .iter()
            .position(|&i| Some(self.entries[i].option_id) == selected)
            .unwrap_or_else(|| self.selected.min(self.len().saturating_sub(1)));
        self.set_rows(self.rows);
    }

    fn filter(&mut self) {
        let text = self.query().trim().to_lowercase();
        let words: Vec<_> = text.split_whitespace().collect();
        let mut ranked = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            let label = entry.label.to_lowercase();
            if !words.iter().all(|word| label.contains(word)) {
                continue;
            }
            let tokens = || label.split_whitespace();
            let rank = if text.is_empty() || label == text {
                0
            } else if label.starts_with(&text) {
                1
            } else if words.iter().all(|word| tokens().any(|w| w == *word)) {
                2
            } else if words
                .iter()
                .all(|word| tokens().any(|w| w.starts_with(word)))
            {
                3
            } else {
                4
            };
            ranked.push((rank, index));
        }
        ranked.sort_unstable();
        self.matches = ranked.into_iter().map(|(_, i)| i).collect();
    }

    pub fn len(&self) -> usize {
        self.matches.len()
    }

    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn selected(&self) -> Option<&Entry<Id>> {
        self.matches.get(self.selected).map(|&i| &self.entries[i])
    }

    /// Stable across filtering and replacement of the underlying list.
    pub fn option_id(&self, index: usize) -> u32 {
        self.entries[self.matches[index]].option_id
    }

    /// Each row carries its absolute match index for select(), even after scrolling.
    pub fn visible(&self) -> impl ExactSizeIterator<Item = (usize, &Entry<Id>, bool)> {
        self.matches[self.offset()..]
            .iter()
            .take(self.rows)
            .enumerate()
            .map(|(row, &i)| {
                let index = self.offset + row;
                (index, &self.entries[i], index == self.selected)
            })
    }

    pub fn select(&mut self, index: usize) {
        if index < self.len() {
            self.selected = index;
            self.offset = self
                .offset
                .clamp((index + 1).saturating_sub(self.rows), index);
        }
    }

    pub fn step(&mut self, forward: bool) {
        if !self.is_empty() {
            let count = self.len();
            let delta = if forward { 1 } else { count - 1 };
            self.select((self.selected + delta) % count);
        }
    }

    pub fn set_rows(&mut self, rows: usize) {
        self.rows = rows.max(1);
        self.offset = self.offset.min(self.len().saturating_sub(self.rows));
        self.select(self.selected);
    }

    /// Scroll down for positive deltas. Keep the current selection until
    /// it would leave the visible rows, then choose the closest visible row.
    pub fn scroll(&mut self, delta: isize) {
        let end = self.len().saturating_sub(self.rows);
        self.offset = self.offset.saturating_add_signed(delta).min(end);
        self.selected = self
            .selected
            .clamp(self.offset, self.offset + self.rows - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette(rows: usize) -> Palette<usize> {
        let labels = ["unstable", "close tab", "tab next", "tab", "tab previous"];
        Palette::new(
            labels
                .into_iter()
                .enumerate()
                .map(|(i, l)| Entry::new(i as u32 + 1, i, l, ""))
                .collect(),
            rows,
        )
    }

    #[test]
    fn filtering_ranks_words_and_retains_the_original_ids() {
        let mut p = palette(8);
        p.set_query(" TAB ");
        assert_eq!(
            p.visible().map(|(_, e, _)| e.id).collect::<Vec<_>>(),
            [3, 2, 4, 1, 0]
        );
        p.set_query("tab   CLO");
        assert_eq!(p.selected().unwrap().id, 1);
        assert_eq!(p.len(), 1);
        p.set_query("nothing");
        p.step(false);
        p.scroll(1);
        assert!(p.selected().is_none());
        assert_eq!(p.visible().len(), 0);
        p.set_query("");
        assert_eq!(p.selected().unwrap().id, 0);
    }

    #[test]
    fn a_whole_number_beats_a_partial_match() {
        let mut p = Palette::new(
            vec![
                Entry::new(12, 12, "select tab 12", ""),
                Entry::new(1, 1, "select tab 1", ""),
            ],
            1,
        );
        p.set_query("tab 1");
        assert_eq!(p.selected().unwrap().id, 1);
    }

    #[test]
    fn navigation_wraps_and_scroll_and_resize_keep_the_selection_in_view() {
        let mut p = palette(2);
        p.step(false);
        assert_eq!(p.offset(), 3);
        assert_eq!(p.selected().unwrap().id, 4);
        p.step(true);
        assert_eq!(p.offset(), 0);
        p.scroll(isize::MAX);
        assert_eq!(p.selected().unwrap().id, 3);
        let last = p.visible().last().unwrap().0;
        p.select(last);
        p.set_rows(1);
        assert_eq!(p.offset(), 4);
        assert!(p.visible().next().unwrap().2);
        p.set_rows(3);
        assert_eq!(p.offset(), 2);
        p.scroll(isize::MIN);
        assert_eq!(p.selected().unwrap().id, 2);
        p.set_query("tab");
        assert_eq!(p.offset(), 0);
        assert_eq!(p.selected().unwrap().id, 3);
    }
}
