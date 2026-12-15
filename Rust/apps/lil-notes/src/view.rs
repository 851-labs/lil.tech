mod macos;

use super::{Cmd, Notes};
use crate::model::Entry;
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{Align, ButtonStyle, Color, Control, Rect, Ui};

const PAPER: Color = Color::rgb(0x17181f);
const SIDEBAR: Color = Color::rgb(0x202125);
const RULE: Color = Color::rgb(0x36373c);
const TEXT: Color = Color::rgb(0xf3f2ef);
const MUTED: Color = Color::rgb(0xb0b0b8);
const GOLD: Color = Color::rgb(0xf5c66c);
const SELECTED: Color = Color::rgb(0x453b2c);
const ROW: f32 = 62.;

pub(crate) const NEW: u32 = 1;
pub(crate) const PIN: u32 = 2;
pub(crate) const PREVIOUS: u32 = 3;
pub(crate) const NEXT: u32 = 4;

fn style(fill: Color, text: Color) -> ButtonStyle {
    ButtonStyle {
        fill,
        text,
        focus: GOLD,
        size: 13.,
        bold: true,
        ..ButtonStyle::default()
    }
}

fn panels(bounds: Rect) -> [Rect; 2] {
    let width = (bounds.w * 0.31).round().clamp(204., 288.);
    row(bounds, 0., [Fixed(width), Weight(1.)])
}

fn sections(panel: Rect) -> [Rect; 4] {
    column(panel, 0., [Fixed(32.), Fixed(54.), Weight(1.), Fixed(50.)])
}

fn inset_x(rect: Rect, pad: f32) -> Rect {
    Rect::new(rect.x + pad, rect.y, (rect.w - 2. * pad).max(0.), rect.h)
}

impl Notes {
    fn list_position(&self, list: Rect) -> (usize, f32) {
        let count = (list.h / ROW).floor() as usize;
        let start = self.selected.saturating_sub(count / 2) as f32;
        let last = self.entries.len().saturating_sub(count) as f32;
        (count, self.scroll.unwrap_or(start).min(last))
    }

    pub(crate) fn scroll_list(&mut self, bounds: Rect, x: f32, y: f32, delta: f32) -> bool {
        let list = sections(panels(bounds)[0])[2];
        if !list.contains(x, y) || !delta.is_finite() {
            return false;
        }
        let (count, start) = self.list_position(list);
        let max = self.entries.len().saturating_sub(count) as f32;
        let next = (start + delta / ROW).clamp(0., max);
        if next == start {
            return false;
        }
        self.scroll = Some(next);
        true
    }

    pub(crate) fn draw(&self, ui: &mut Ui<Cmd>) {
        if let Some(style) = ui.system_style() {
            return macos::draw(self, ui, style);
        }
        let [side, page] = panels(ui.bounds());
        ui.fill(side, SIDEBAR, 0.);
        ui.fill(page, PAPER, 0.);
        ui.fill(Rect::new(page.x, page.y, 1., page.h), RULE, 0.);
        self.sidebar(ui, side);
        self.page(ui, page);
    }

    fn sidebar(&self, ui: &mut Ui<Cmd>, side: Rect) {
        let [_, top, list, footer] = sections(side);
        let [title, new] = row(inset_x(top, 16.), 4., [Weight(1.), Fixed(94.)]);
        ui.label(10, title, "Notes", 22., TEXT, true, Align::Left);
        ui.button(
            NEW,
            Rect::new(new.x, new.y + 11., new.w, 32.),
            "+ New note",
            Cmd::New,
            style(GOLD, PAPER),
        );

        for (rect, entry, selected) in self.visible_rows(list) {
            note_row(ui, rect, entry, selected);
        }

        let [prev, position, next] = row(
            inset_x(footer, 12.),
            2.,
            [Fixed(66.), Weight(1.), Fixed(56.)],
        );
        let nav_style = style(SIDEBAR, MUTED);
        ui.button(
            PREVIOUS,
            prev.inset(4.),
            "Previous",
            Cmd::Previous,
            nav_style,
        );
        ui.button(NEXT, next.inset(4.), "Next", Cmd::Next, nav_style);
        let progress = format!("{} / {}", self.selected + 1, self.entries.len());
        ui.label(11, position, progress, 12., MUTED, false, Align::Center);
    }

    fn page(&self, ui: &mut Ui<Cmd>, panel: Rect) {
        let pad = (panel.w * 0.05).clamp(18., 36.);
        let [_, header, body, footer] = sections(inset_x(panel, pad));
        let entry = &self.entries[self.selected];
        let [info, pin] = row(header, 8., [Weight(1.), Fixed(90.)]);
        ui.label(
            12,
            info,
            "This session only",
            13.,
            MUTED,
            false,
            Align::Left,
        );
        let (label, tint) = if entry.pinned {
            ("★  Unpin", GOLD)
        } else {
            ("☆  Pin", TEXT)
        };
        ui.button(
            PIN,
            Rect::new(pin.x, pin.y + 11., pin.w, 32.),
            label,
            Cmd::Pin,
            style(RULE, tint),
        );

        ui.fill(Rect::new(header.x, header.bottom(), header.w, 1.), RULE, 0.);
        let editor = Rect::new(body.x, body.y + 14., body.w, (body.h - 20.).max(0.));
        entry.editor(ui, editor);

        ui.fill(Rect::new(footer.x, footer.y, footer.w, 1.), RULE, 0.);
        ui.label(13, footer, entry.counts(), 12., MUTED, false, Align::Left);
    }

    // Both layouts use the same viewport and row pitch as scroll_list.
    fn visible_rows(&self, list: Rect) -> impl Iterator<Item = (Rect, &Entry, bool)> {
        let (count, start) = self.list_position(list);
        let start = start.round() as usize;
        self.entries
            .iter()
            .skip(start)
            .take(count)
            .enumerate()
            .map(move |(i, entry)| {
                let rect = Rect::new(
                    list.x + 10.,
                    list.y + ROW * i as f32,
                    list.w - 20.,
                    ROW - 4.,
                );
                (rect, entry, start + i == self.selected)
            })
    }
}

impl Entry {
    fn editor(&self, ui: &mut Ui<Cmd>, rect: Rect) {
        ui.editor_versioned(
            self.editor_id(),
            rect,
            &self.text,
            "Start typing a note…",
            self.editor_version,
        );
    }

    fn counts(&self) -> String {
        let words = self
            .text
            .split_whitespace()
            .filter(|s| s.chars().any(char::is_alphanumeric))
            .count();
        let chars = self.text.chars().count();
        format!(
            "{}   ·   {}",
            quantity(words, "word"),
            quantity(chars, "character")
        )
    }

    // Inspection exposes control names. Keep the title and preview in the drawing only.
    fn choice(&self, selected: bool) -> Control<Cmd> {
        let pinned = if self.pinned { ", pinned" } else { "" };
        Control::choice(
            format!("Note {}{pinned}", self.id),
            selected,
            Cmd::Select(self.id),
        )
    }

    fn preview(&self) -> (&str, &str) {
        let mut lines = self
            .text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty());
        (
            lines.next().unwrap_or("Untitled"),
            lines.next().unwrap_or("No additional text"),
        )
    }
}

fn quantity(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

fn note_row(ui: &mut Ui<Cmd>, rect: Rect, entry: &Entry, selected: bool) {
    let (title, subtitle) = entry.preview();
    let background = if selected { SELECTED } else { SIDEBAR };
    let choice = entry.choice(selected);
    ui.custom(entry.editor_id() + 1, rect, choice, move |scene, state| {
        let border = if state.input.focused { 2. } else { 0. };
        scene.quad(rect, state.background(background), 8., border, GOLD);
        if selected {
            let bar = Rect::new(rect.x, rect.y + 13., 3., rect.h - 26.);
            scene.quad(bar, GOLD, 1.5, 0., Color::TRANSPARENT);
        }
    });
    let inner = inset_x(rect, 14.);
    let [_, top, lower, _] = column(inner, 0., [Fixed(7.), Weight(1.), Weight(1.), Fixed(7.)]);
    let [title_rect, star] = row(
        top,
        0.,
        [Weight(1.), Fixed(if entry.pinned { 18. } else { 0. })],
    );
    if entry.pinned {
        ui.text(star, "★", 13., GOLD, true, Align::Right);
    }
    let color = if selected { GOLD } else { TEXT };
    ui.ellipsized_text(title_rect, title, 14., color, true, Align::Left);
    ui.ellipsized_text(lower, subtitle, 12., MUTED, false, Align::Left);
}
