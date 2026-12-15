use super::{Mail, Targets};
use crate::MESSAGES;
use lil_macos::Paragraph;
use lil_macos::access::Control;
use lil_scene::{Align, Color, Rect, Scene};

struct Message {
    name: &'static str,
    initials: &'static str,
    time: &'static str,
    subject: &'static str,
    body: &'static str,
    tint: Color,
}

const MESSAGES_UI: [Message; 4] = [
    Message {
        name: "Ada Park",
        initials: "AP",
        time: "11:24",
        subject: "A few notes on the proofs",
        body: "Hi,\n\nI’ve left the new proofs next to the printer. Could you take a look at the cover before we send everything over this afternoon?\n\nThere’s one copy on the lighter stock and one on the recycled paper. I’m leaning toward the second one, especially for the photographs.\n\nThanks,\nAda",
        tint: Color::rgb(0xf2b698),
    },
    Message {
        name: "Ben Ortiz",
        initials: "BO",
        time: "10:52",
        subject: "Saturday’s ride",
        body: "Hey,\n\nThe path by the river is open again. Want to take the long way to the market on Saturday?\n\nI can meet you at the bridge at nine. Bring a bag for the peaches.\n\nBen",
        tint: Color::rgb(0xa3d8c5),
    },
    Message {
        name: "Cleo Chen",
        initials: "CC",
        time: "10:16",
        subject: "Studio keys",
        body: "Hi,\n\nI picked up the spare keys. I’ll leave a set in your drawer before I head out this afternoon.\n\nCleo",
        tint: Color::rgb(0xe3b5f0),
    },
    Message {
        name: "Dani Lee",
        initials: "DL",
        time: "9:41",
        subject: "Lunch on Thursday",
        body: "Hey Alex,\n\nAre you free for lunch on Thursday? I booked a table for two at the little Italian place across from the studio. They have a courtyard out back if the weather holds.\n\nI’ll bring the first prints from the trip. I’d love your help picking a few for the wall by the entrance.\n\nDoes noon work for you?\n\nDani",
        tint: Color::rgb(0xb6c3ff),
    },
];
// Sender actions use their original u8 message IDs.
const RELOAD: u32 = 256;
const REVERT: u32 = 257;

const TEXT: Color = Color::rgb(0xe8e8f0);
const ACCENT: Color = Color::rgb(0x8fa2ff);
const WINDOW: Color = Color::rgb(0x0c0c10);
const DIM: Color = Color::rgb(0xa3a3b4);
const RULE: Color = Color::rgb(0x353541);
const LEADING: f32 = 23.;
const SIZE: f32 = 15.;

struct Paint<'a> {
    scene: &'a mut Scene,
    opacity: f32,
}

impl Paint<'_> {
    fn label(&mut self, rect: Rect, text: &str, size: f32, color: Color, bold: bool, align: Align) {
        self.scene
            .text(rect, text, size, color.opacity(self.opacity), bold, align);
    }

    fn fill(&mut self, rect: Rect, color: Color, radius: f32) {
        self.scene.quad(
            rect,
            color.opacity(self.opacity),
            radius,
            0.,
            Color::TRANSPARENT,
        );
    }

    fn avatar(&mut self, x: f32, y: f32, size: f32, message: &Message) {
        let circle = Rect::new(x, y, size, size);
        self.fill(circle, message.tint.opacity(0.15), size * 0.5);
        self.label(
            circle,
            message.initials,
            12.,
            message.tint,
            true,
            Align::Center,
        );
    }
}

impl Mail {
    /// Describe only the inbox and reader. AppKit owns the reply editor.
    pub fn controls(&self, viewport: Rect) -> Vec<Control<'static>> {
        let mut controls = Vec::new();
        for &(id, rect) in &self.targets.rows {
            if let Some(bounds) = rect.intersection(viewport) {
                let sender = MESSAGES_UI[usize::from(id - 1)].name;
                controls.push(Control::Row(
                    u32::from(id),
                    sender,
                    bounds,
                    id == self.selected,
                ));
            }
        }
        for (id, label, target) in [
            (RELOAD, "Reload", self.targets.reload),
            (REVERT, "Revert", self.targets.rollback),
        ] {
            if let Some(bounds) = target.and_then(|r| r.intersection(viewport)) {
                controls.push(Control::Button(id, label, bounds));
            }
        }
        let message = &MESSAGES_UI[self.index()];
        let title = 2 * u32::from(self.selected);
        if let Some(bounds) = self.targets.title.intersection(viewport) {
            controls.push(Control::Text(title, message.subject, bounds));
        }
        if let Some(bounds) = self.targets.body.intersection(viewport) {
            controls.push(Control::Text(title + 1, message.body, bounds));
        }
        controls
    }

    pub fn activate_control(&mut self, id: u32, viewport: Rect) -> bool {
        let visible = |r: Rect| r.intersection(viewport).is_some();
        match id {
            RELOAD if self.targets.reload.is_some_and(visible) => self.reload(),
            REVERT if self.targets.rollback.is_some_and(visible) => self.rollback(),
            _ => u8::try_from(id).is_ok_and(|id| {
                self.targets
                    .rows
                    .iter()
                    .any(|&(row, r)| row == id && visible(r))
                    && self.select(id)
            }),
        }
    }

    /// A hidden pane has no live controls, even if the last frame drew it.
    pub fn hide(&mut self) {
        self.targets = Targets::default();
    }

    /// Paint only the inbox. The host supplies the pane and clips the scene.
    pub fn draw(&mut self, scene: &mut Scene, rect: Rect, opacity: f32, native: bool) {
        self.hide();
        let mut paint = Paint { scene, opacity };
        self.paint(&mut paint, rect, native && opacity > 0.99);
    }

    fn paint(&mut self, p: &mut Paint<'_>, rect: Rect, native: bool) {
        let Rect { x, y, w, h } = rect;
        if w < 210. || h < 164. {
            p.label(rect, "Mail", 15., TEXT, true, Align::Center);
            return;
        }
        let wide = w >= 620. && h >= 316.;
        let split = (w * 0.30).clamp(240., 310.).round();
        let list = if wide {
            Rect::new(x, y, split, h)
        } else {
            Rect::new(x, y, w, 46.)
        };
        self.inbox(p, list, wide);
        let reader = if wide {
            Rect::new(x + split, y, w - split, h)
        } else {
            Rect::new(x, y + list.h, w, h - list.h)
        };
        self.reader(p, reader, native);
    }

    fn inbox(&mut self, p: &mut Paint<'_>, list: Rect, wide: bool) {
        let Rect { x, y, w, h } = list;
        let ids = self.filter.current().ids();
        let count = ids.len();
        let chosen = Color::rgb(0x303653);
        if !wide {
            let step = (w - 12.) / count.max(1) as f32;
            for (i, &id) in ids.iter().enumerate() {
                let row = Rect::new(x + 6. + i as f32 * step, y + 6., step - 2., h - 12.);
                let m = &MESSAGES_UI[id as usize - 1];
                if id == self.selected {
                    p.fill(row, chosen, 7.);
                }
                p.label(
                    row,
                    if step >= 94. { m.name } else { m.initials },
                    13.,
                    TEXT,
                    true,
                    Align::Center,
                );
                self.targets.rows.push((id, row));
            }
            if ids.is_empty() {
                p.label(list, "No matching messages", 13., DIM, false, Align::Center);
            }
            p.fill(Rect::new(x, list.bottom() - 1., w, 1.), RULE, 0.);
            return;
        }

        p.fill(list, Color::rgb(0x191920), 8.);
        p.fill(Rect::new(list.right() - 1., y, 1., h), RULE, 0.);
        let title = Rect::new(x + 18., y, w - 38., 68.);
        p.label(title, "Inbox", 21., TEXT, true, Align::Left);
        p.label(
            title,
            &format!("{count} of {}", MESSAGES.len()),
            12.,
            DIM,
            false,
            Align::Right,
        );
        let step = ((h - 68. - 70.) / 4.).clamp(42., 70.);
        for (i, &id) in ids.iter().enumerate() {
            let row = Rect::new(x + 8., y + 68. + i as f32 * step, w - 17., step - 4.);
            let m = &MESSAGES_UI[id as usize - 1];
            self.targets.rows.push((id, row));
            if self.selected == id {
                p.fill(row, chosen, 8.);
            }
            let mid = row.y + row.h / 2.;
            p.avatar(row.x + 10., mid - 16., 32., m);
            let text = Rect::new(row.x + 52., mid - 19., row.w - 64., 19.);
            p.label(
                text,
                m.name,
                14.,
                TEXT,
                MESSAGES[id as usize - 1].1,
                Align::Left,
            );
            p.label(text, m.time, 11., DIM, false, Align::Right);
            p.label(
                text.translated(0., 20.),
                m.subject,
                12.,
                DIM,
                false,
                Align::Left,
            );
        }
        if ids.is_empty() {
            p.label(
                Rect::new(x, y + 70., w, 35.),
                "No matching messages",
                13.,
                DIM,
                false,
                Align::Center,
            );
        }
        let info = Rect::new(x + 18., list.bottom() - 54., w - 36., 36.);
        p.fill(Rect::new(info.x, info.y - 10., info.w, 1.), RULE, 0.);
        let (status, tint) = if self.filter.current().pending() {
            ("Building…".into(), ACCENT)
        } else if self.filter.current().last_error().is_some() {
            ("Edit failed".into(), Color::rgb(0xf2ab94))
        } else if self.filter.path().is_some() {
            (format!("Filter v{}", self.filter.current().revision()), DIM)
        } else {
            ("Unread work mail".into(), DIM)
        };
        p.label(info, &status, 12., tint, false, Align::Left);
        if self.filter.path().is_some() {
            let reload = Rect::new(info.right() - 54., info.y, 54., info.h);
            p.label(reload, "Reload", 12., ACCENT, false, Align::Right);
            self.targets.reload = Some(reload);
            if self.filter.current().can_rollback() {
                let rollback = reload.translated(-54., 0.);
                p.label(rollback, "Revert", 12., ACCENT, false, Align::Right);
                self.targets.rollback = Some(rollback);
            }
        }
    }

    fn reader(&mut self, p: &mut Paint<'_>, rect: Rect, native: bool) {
        let i = self.index();
        let message = &MESSAGES_UI[i];
        let pad = (rect.w * 0.055).clamp(12., 42.).round();
        let x = rect.x + pad;
        let w = rect.w - 2. * pad;
        let large = rect.h > 282.;
        let title = Rect::new(
            x,
            rect.y + if large { 21. } else { 3. },
            w,
            if large { 38. } else { 27. },
        );
        self.targets.title = title;
        p.label(
            title,
            message.subject,
            if large { 24. } else { 15. },
            TEXT,
            true,
            Align::Left,
        );
        let mut start = title.bottom() + 8.;
        if large {
            p.avatar(x, start, 36., message);
            let author = Rect::new(x + 46., start - 2., w - 46., 20.);
            p.label(author, message.name, 14., TEXT, true, Align::Left);
            p.label(
                author.translated(0., 19.),
                MESSAGES[i].2,
                12.,
                DIM,
                false,
                Align::Left,
            );
            if w > 270. {
                let tag = if self.filter.current().ids().contains(&self.selected) {
                    message.time
                } else {
                    "Outside filter"
                };
                p.label(author, tag, 12., DIM, false, Align::Right);
            }
            start += 64.;
        }

        let bottom = rect.bottom() - if large { 20. } else { 10. };
        let reply = Rect::new(x, bottom - 42., w, 42.);
        let end = reply.y - if large { 44. } else { 8. };
        self.targets.body = Rect::new(x, start, w, (end - start).max(0.));
        self.body(p);
        if large {
            let caption = Rect::new(x, reply.y - 29., w, 25.);
            p.label(caption, "Reply", 12., DIM, true, Align::Left);
            p.label(caption, "Local draft", 12., DIM, false, Align::Right);
        }
        p.scene.quad(
            reply,
            WINDOW.opacity(0.48 * p.opacity),
            9.,
            1.,
            Color::rgb(0x494958).opacity(p.opacity),
        );
        let field = Rect::new(reply.x + 13., reply.y + 10., w - 26., 22.);
        if native
            && p.scene
                .viewport()
                .intersection(field)
                .is_some_and(|r| r.w + 0.01 >= field.w && r.h + 0.01 >= field.h)
        {
            self.targets.reply = Some(field);
        } else {
            let draft = &self.letters[i].draft;
            let (text, color) = if draft.is_empty() {
                ("Write a reply…", DIM)
            } else {
                (draft.as_str(), TEXT)
            };
            p.label(field, text, 15., color, false, Align::Left);
        }
    }

    /// The last layout of the selected message, in local coordinates.
    pub fn message_layout(&self) -> Option<&Paragraph> {
        self.paragraph.as_ref()
    }

    /// Lay out the selected message at a given width without changing the reader.
    pub fn measure_message(&self, width: f32) -> Option<Paragraph> {
        Paragraph::new(MESSAGES_UI[self.index()].body, width, SIZE, false, LEADING)
    }

    fn body(&mut self, p: &mut Paint<'_>) {
        let bounds = self.targets.body;
        if bounds.h <= 0. {
            return;
        }
        if self
            .paragraph
            .as_ref()
            .is_none_or(|v| v.lines()[0].bounds.w != bounds.w)
        {
            self.paragraph = self.measure_message(bounds.w);
        }
        let Some(text) = &self.paragraph else { return };
        let i = self.index();
        let state = &mut self.letters[i];
        let limit = (text.height() - bounds.h).max(0.);
        state.scroll = state.scroll.min(limit);
        let y = bounds.y - state.scroll;
        let opacity = p.opacity;
        p.scene.with_clip(bounds, |scene| {
            if let Some(bytes) = state.highlight.clone() {
                for highlight in text.range_bounds(bytes) {
                    scene.rect(
                        highlight.translated(bounds.x, y),
                        Color::rgb(0x424c80).opacity(opacity),
                    );
                }
            }
            for line in text.lines() {
                let row = line.bounds.translated(bounds.x, y);
                if row.intersection(bounds).is_some() {
                    scene.text(
                        row,
                        &text.text()[line.bytes.clone()],
                        SIZE,
                        TEXT.opacity(opacity),
                        false,
                        Align::Left,
                    );
                }
            }
        });
        if limit > 0. {
            let h = (bounds.h.powi(2) / text.height()).max(8.).min(bounds.h);
            let y = bounds.y + (bounds.h - h) * state.scroll / limit;
            p.fill(
                Rect::new(bounds.right() + 5., y, 3., h),
                DIM.opacity(0.6),
                1.5,
            );
        }
    }
}
