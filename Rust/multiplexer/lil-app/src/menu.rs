//! Command palette layout, hit testing and drawing share the same row bounds.

use lil_scene::{Align, Color, Rect, Scene};
use lil_session::Session;

use crate::{palette::Palette, theme, workspace_palette};

const ROW: f32 = 34.;
const HEADER: f32 = 54.;
const FOOTER: f32 = 40.;
const INSET: f32 = 7.;
pub const PLACEHOLDER: &str = "Search commands";

pub struct Menu {
    pub choices: Palette<String>,
    bounds: Rect,
    pressed: Option<u32>,
    scrolling: f32,
}

impl Menu {
    pub fn new(session: &Session, width: f32, height: f32) -> Self {
        let mut menu = Self {
            choices: workspace_palette::open(session, 8),
            bounds: Rect::default(),
            pressed: None,
            scrolling: 0.,
        };
        menu.resize(width, height);
        menu
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        let w = (width - 56.).clamp(0., 512.);
        let top = (height * 0.15).round().clamp(44., 132.);
        let rows = ((height - top - 24. - HEADER - FOOTER) / ROW)
            .floor()
            .clamp(1., 8.);
        self.choices.set_rows(rows as usize);
        self.bounds = Rect::new(
            ((width - w) / 2.).round(),
            top,
            w,
            HEADER + rows * ROW + FOOTER,
        );
    }

    pub fn field(&self) -> Rect {
        let b = self.bounds;
        Rect::new(b.x + 44., b.y + 14., b.w - 112., 22.)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.bounds.contains(x, y)
    }

    fn row(&self, index: usize) -> Rect {
        let b = self.bounds;
        let y = b.y + HEADER + (index - self.choices.offset()) as f32 * ROW;
        Rect::new(b.x + INSET, y, b.w - 2. * INSET, ROW)
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.choices
            .visible()
            .find(|&(i, _, _)| self.row(i).contains(x, y))
            .map(|(i, _, _)| i)
    }

    pub fn options(&self) -> impl Iterator<Item = (u32, &str, Rect, bool)> {
        self.choices.visible().map(|(i, entry, selected)| {
            (
                self.choices.option_id(i),
                entry.label.as_str(),
                self.row(i),
                selected,
            )
        })
    }

    pub fn select_option(&mut self, id: u32) -> bool {
        let row = self
            .choices
            .visible()
            .find(|&(i, _, _)| self.choices.option_id(i) == id);
        if let Some((index, _, _)) = row {
            self.choices.select(index);
            return true;
        }
        false
    }

    pub fn hover(&mut self, x: f32, y: f32) -> bool {
        if let Some(i) = self.hit(x, y) {
            if self
                .choices
                .visible()
                .any(|(index, _, selected)| index == i && selected)
            {
                return false;
            }
            self.choices.select(i);
            return true;
        }
        false
    }

    pub fn press(&mut self, x: f32, y: f32) {
        let hit = self.hit(x, y);
        self.pressed = hit.map(|i| self.choices.option_id(i));
        if let Some(i) = hit {
            self.choices.select(i);
        }
    }

    pub fn release(&mut self, x: f32, y: f32) -> bool {
        let (Some(id), Some(index)) = (self.pressed.take(), self.hit(x, y)) else {
            return false;
        };
        if self.choices.option_id(index) != id {
            return false;
        }
        self.choices.select(index);
        true
    }

    pub fn scroll(&mut self, points: f32) -> bool {
        self.scrolling += points;
        let rows = (self.scrolling / ROW).trunc() as isize;
        self.scrolling -= rows as f32 * ROW;
        let old = self.choices.offset();
        self.choices.scroll(rows);
        self.choices.offset() != old
    }

    pub fn draw(&self, scene: &mut Scene, native_field: bool) {
        let b = self.bounds;
        let edge = Color::rgb(0x40404f);
        let hint = Color::rgb(0xaaaabb);
        scene.rect(scene.viewport(), Color::rgb(0x04040a).opacity(0.50));
        for pad in [10., 5., 2.] {
            scene.quad(
                b.inset(-pad).translated(0., 8.),
                Color::rgb(0).opacity(0.13),
                14. + pad,
                0.,
                Color::TRANSPARENT,
            );
        }
        scene.quad(b, theme::PANE_FOCUSED, 14., 1., edge);
        scene.text(
            Rect::new(b.x + 14., b.y, 22., 50.),
            "⌘",
            18.,
            theme::ACCENT,
            false,
            Align::Center,
        );
        if !native_field {
            let query = self.choices.query();
            let (label, color) = if query.is_empty() {
                (PLACEHOLDER, hint)
            } else {
                (query, theme::TEXT)
            };
            scene.text(self.field(), label, 15., color, false, Align::Left);
        }
        let key = Rect::new(b.right() - 49., b.y + 15., 32., 20.);
        scene.quad(key, theme::TAB_ACTIVE, 5., 1., edge);
        scene.text(key, "esc", 11., hint, false, Align::Center);
        scene.rect(
            Rect::new(b.x + 1., b.y + HEADER - INSET, b.w - 2., 1.),
            edge,
        );
        if self.choices.is_empty() {
            scene.text(
                self.row(0),
                "No matching commands",
                14.,
                hint,
                false,
                Align::Center,
            );
        }
        for (i, item, selected) in self.choices.visible() {
            let row = self.row(i);
            if selected {
                scene.quad(row, Color::rgb(0x343c60), 7., 0., Color::TRANSPARENT);
            }
            let label = Rect::new(row.x + 12., row.y, row.w - 116., row.h);
            scene.text(label, &item.label, 14., theme::TEXT, false, Align::Left);
            let chord = Rect::new(row.right() - 98., row.y, 84., row.h);
            scene.text(
                chord,
                &item.shortcut,
                13.,
                if selected { theme::TEXT } else { hint },
                false,
                Align::Right,
            );
        }
        let y = b.bottom() - FOOTER + INSET;
        scene.rect(Rect::new(b.x + 1., y, b.w - 2., 1.), edge);
        let footer = Rect::new(b.x + 19., y, b.w - 38., b.bottom() - y);
        let count = self.choices.len();
        let plural = if count == 1 { "" } else { "s" };
        scene.text(
            footer,
            format!("{count} command{plural}"),
            12.,
            hint,
            false,
            Align::Left,
        );
        scene.text(
            footer,
            "↑ ↓  Navigate      ↩  Run",
            12.,
            hint,
            false,
            Align::Right,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_between_press_and_release_does_not_run_a_different_action() {
        let mut menu = Menu::new(&Session::default(), 820., 560.);
        let row = menu.row(0);
        menu.press(row.x, row.y);
        menu.choices.set_query("split");
        assert!(!menu.release(row.x, row.y));
    }

    #[test]
    fn mouse_wheel_and_resize_all_use_the_same_rows() {
        let mut menu = Menu::new(&Session::default(), 820., 560.);
        assert_eq!(menu.choices.visible().len(), 8);
        let row = menu.row(2);
        menu.press(row.x, row.y);
        assert!(!menu.release(row.x, row.bottom()));
        assert!(!menu.scroll(17.));
        assert!(menu.scroll(17.));
        assert_eq!(menu.choices.offset(), 1);
        menu.resize(520., 340.);
        let row = menu.row(2);
        assert_eq!(menu.hit(row.x, row.y), Some(2));
        menu.press(row.x, row.y);
        assert!(menu.release(row.x, row.y));
        assert_eq!(menu.choices.selected().unwrap().id, "pane split down");
        assert!(menu.bounds.bottom() <= 340.);
    }
}
