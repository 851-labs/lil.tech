//! Track the section chosen by keyboard separately from the pixel offset. Several
//! sections can be fully visible at once, especially in a tall window.
use crate::{Page, Playground, pages};
use lil_ui::{Input, Rect};

#[derive(Default)]
pub struct Sections {
    pub index: usize,
    pub offset: f32,
    pub viewport: Rect,
    grab: Option<f32>,
}

impl Sections {
    // Where a live example would be cut by a viewport edge, in page coordinates.
    fn sample_at(page: Page, edge: f32) -> Option<std::ops::Range<f32>> {
        let mut y = pages::Case::TOP;
        for case in pages::cases(page) {
            let top = y + case.header_height();
            let bottom = top + case.sample_height();
            if edge > top + pages::Case::INSET && edge < bottom - pages::Case::INSET {
                return Some(top..bottom);
            }
            y += case.stride();
        }
        None
    }

    fn limit(&self, page: Page) -> f32 {
        let content: f32 = pages::cases(page).iter().map(|c| c.stride()).sum();
        let end = (content - self.viewport.h).max(0.);
        // Leave a little space after the last snippet if stopping exactly
        // there would leave half of the previous control under the title.
        Self::sample_at(page, end).map_or(end, |sample| sample.end)
    }

    pub fn rail(&self) -> Rect {
        let v = self.viewport;
        Rect::new(v.right() - 14., v.y + 4., 14., v.h - 8.)
    }

    pub fn thumb(&self, page: Page) -> Option<Rect> {
        let rail = self.rail();
        let max = self.limit(page);
        if max <= 0. || rail.h < 40. {
            return None;
        }
        let h = (rail.h * self.viewport.h / (self.viewport.h + max)).max(36.);
        let y = rail.y + (rail.h - h) * self.offset / max;
        Some(Rect::new(rail.x + 4., y, 6., h))
    }

    pub fn resize(&mut self, page: Page, viewport: Rect) {
        self.viewport = viewport;
        self.grab = None;
        self.jump(page, self.index);
    }

    pub fn jump(&mut self, page: Page, index: usize) {
        let cases = pages::cases(page);
        self.index = index;
        let y: f32 = cases[..index].iter().map(|c| c.stride()).sum();
        self.offset = y.min(self.limit(page));
        // Keep adjacent controls whole when jumping from search or the
        // keyboard. Scrolling by hand remains continuous.
        if let Some(next) = Self::sample_at(page, self.offset + self.viewport.h) {
            let before = next.start - self.viewport.h;
            if before >= 0.
                && next.start >= y + cases[index].stride()
                && Self::sample_at(page, before).is_none()
            {
                self.offset = before;
            }
        }
    }

    pub fn reveal(&mut self, page: Page, index: usize) {
        let cases = pages::cases(page);
        let start: f32 = cases[..index].iter().map(|c| c.stride()).sum();
        let end = start + cases[index].stride();
        self.index = index;
        if start < self.offset || end > self.offset + self.viewport.h {
            self.jump(page, index);
        }
    }

    pub fn scroll_to(&mut self, page: Page, offset: f32) {
        let limit = self.limit(page);
        if limit <= 0. || !offset.is_finite() {
            return;
        }
        self.offset = offset.clamp(0., limit);
        let mut y = 0.;
        for (index, case) in pages::cases(page).iter().enumerate() {
            if self.offset < limit && y > self.offset + 30. {
                break;
            }
            self.index = index;
            y += case.stride();
        }
    }

    pub fn pointer(&mut self, page: Page, input: Input) -> bool {
        let Some(thumb) = self.thumb(page) else {
            return false;
        };
        let rail = self.rail();
        match input {
            Input::Press { x, y } if rail.contains(x, y) => {
                if (thumb.y..thumb.bottom()).contains(&y) {
                    self.grab = Some(y - thumb.y);
                } else {
                    let dy = (y - thumb.y).signum() * (self.viewport.h - 40.);
                    self.scroll_to(page, self.offset + dy);
                }
            }
            Input::Move {
                y, pressed: true, ..
            } if self.grab.is_some() => {
                let fraction = (y - rail.y - self.grab.unwrap()) / (rail.h - thumb.h);
                self.scroll_to(page, self.limit(page) * fraction);
            }
            Input::Cancel | Input::Move { pressed: false, .. } | Input::Release { .. } => {
                return self.grab.take().is_some();
            }
            _ => return false,
        }
        true
    }
}

impl Playground {
    pub fn choose_case(&mut self, index: usize) -> Result<(), String> {
        if !self.page.matches(&self.query) || index >= pages::cases(self.page).len() {
            return Err("Choose a visible example and a valid case.".into());
        }
        self.sections.jump(self.page, index);
        if let Some(id) = pages::cases(self.page)[index].field {
            self.focus = Some(id);
        }
        Ok(())
    }

    pub fn case_named(&mut self, name: &str) -> Result<(), String> {
        let cases = pages::cases(self.page);
        let name = name.trim();
        let index = name
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .or_else(|| {
                cases
                    .iter()
                    .position(|case| case.title.eq_ignore_ascii_case(name))
            })
            .ok_or("Supply a case number or title.")?;
        self.choose_case(index)
    }
}
