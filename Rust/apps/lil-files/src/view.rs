//! The list clip is shared by drawing, hit testing and accessibility.
use crate::browser::{Browser, Command, ROW};
use crate::folder::{Entry, Folder, PIN_LIMIT, Sort};
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{
    Align::{Center, Left, Right},
    ButtonStyle, Color, Control, Icon, Rect, Ui,
};

pub const SEARCH: u32 = 3;
const TEXT: Color = Color::rgb(0xf2f5fa);
const MUTED: Color = Color::rgb(0x9ba9bb);
const ACCENT: Color = Color::rgb(0x79baff);
const GOLD: Color = Color::rgb(0xffcb68);
const SURFACE: Color = Color::rgb(0x171c24);
const PANEL: Color = Color::rgb(0x202631);
const LINE: Color = Color::rgb(0x303845);
const ACTIVE: Color = Color::rgb(0x274976);
const PIN_SIZE: f32 = 12.;

pub struct Layout {
    side: Rect,
    title: Rect,
    headings: Rect,
    footer: Rect,
    pub list: Rect,
    pub pins: Rect,
    pub rail: Rect,
}

fn pad(r: Rect, by: f32) -> Rect {
    Rect::new(r.x + by, r.y, (r.w - 2. * by).max(0.), r.h)
}

impl Layout {
    pub fn new(bounds: Rect) -> Self {
        let [side, main] = row(
            bounds,
            0.,
            [Fixed((bounds.w * 0.22).clamp(160., 222.)), Weight(1.)],
        );
        let [_, title, headings, body, footer] = column(
            pad(main, 12.),
            0.,
            [Fixed(34.), Fixed(60.), Fixed(34.), Weight(1.), Fixed(50.)],
        );
        let [list, rail] = row(body, 0., [Weight(1.), Fixed(10.)]);
        let pins = Rect::new(
            side.x + 12.,
            side.y + 192.,
            side.w - 24.,
            (side.h - 238.).clamp(0., 192.),
        );
        Self {
            side,
            title,
            headings,
            list,
            footer,
            pins,
            rail,
        }
    }

    pub fn thumb(&self, b: &Browser) -> Option<Rect> {
        let max = b.list.max_offset();
        if max == 0. {
            return None;
        }
        let r = self.rail;
        let height = (r.h * r.h / (max as f32 + r.h)).clamp(26_f32.min(r.h), r.h);
        let y = r.y + (r.h - height) * (b.list.offset() / max) as f32;
        Some(Rect::new(r.x + 4., y, 5., height))
    }
}

fn style(fill: Color, text: Color) -> ButtonStyle {
    ButtonStyle {
        fill,
        text,
        focus: ACCENT,
        size: 13.,
        radius: 7.,
        bold: true,
    }
}

// Keep the interactive background live between layout passes. Each caller
// draws its own icons and text over it using the same layout as the list.
fn control(ui: &mut Ui<Command>, id: u32, r: Rect, control: Control<Command>, fill: Color) {
    ui.custom(id, r, control, move |scene, state| {
        let border = if state.input.focused { 2. } else { 0. };
        scene.quad(state.rect, state.background(fill), 7., border, ACCENT);
    });
}

fn columns(r: Rect) -> [Rect; 3] {
    // The active sort and its direction stay visible even at minimum width.
    let (kind, size) = if r.w > 500. { (90., 86.) } else { (62., 70.) };
    row(pad(r, 12.), 0., [Weight(1.), Fixed(kind), Fixed(size)])
}

// If most of a short label is shared with another pin, show the part that
// distinguishes the two. Compare only the pinned names, never the full list.
fn pin_name(folder: &Folder, name: &str, width: f32) -> String {
    // Decide when to emphasize a shared prefix here. The renderer owns the
    // exact cut so it can measure the final label with the actual font.
    let capacity = (width / (PIN_SIZE * 0.6)) as usize;
    if name.chars().count() <= capacity {
        return name.to_owned();
    }
    let chars: Vec<_> = name.chars().collect();
    let threshold = (capacity / 2).max(1);
    let mut differences: Vec<_> = folder
        .pins
        .iter()
        .filter_map(|id| folder.entry(*id))
        .map(|other| {
            name.chars()
                .zip(other.name.chars())
                .take_while(|(a, b)| a == b)
                .count()
        })
        .filter(|&n| n >= threshold && n < chars.len())
        .collect();
    differences.sort_unstable();
    differences.dedup();
    if differences.is_empty() {
        return name.to_owned();
    }

    // Two pins can differ in a project number, another pair in a later
    // version. Keep some context for each difference and elide shared words.
    let context = match differences.len() {
        1 => 4,
        2 => 2,
        _ => 0,
    };
    let mut label = String::new();
    let mut end = 0;
    for at in differences {
        let before = chars[end..at]
            .iter()
            .rev()
            .take_while(|ch| ch.is_ascii_alphanumeric())
            .take(context)
            .count();
        if at - before > end {
            label.push('…');
        }
        label.extend(&chars[at - before..=at]);
        end = at + 1;
    }
    label.extend(&chars[end..]);
    label
}

fn item_icon(ui: &mut Ui<Command>, r: Rect, entry: &Entry) -> Rect {
    let color = match entry.kind {
        "Folder" => ACCENT,
        "PDF" => Color::rgb(0xff8987),
        "Table" => Color::rgb(0x7bdbbb),
        "Image" => Color::rgb(0xc0a4ff),
        "Audio" => GOLD,
        "Video" => Color::rgb(0xf29bc5),
        _ => MUTED,
    };
    let [icon, name] = row(r, 9., [Fixed(19.), Weight(1.)]);
    ui.icon(
        if entry.folder() {
            Icon::Folder
        } else {
            Icon::File
        },
        icon,
        color,
    );
    name
}

fn item(ui: &mut Ui<Command>, r: Rect, entry: &Entry, bold: bool) {
    let name = item_icon(ui, r, entry);
    ui.ellipsized_text(name, &entry.name, 13., TEXT, bold, Left);
}

fn sidebar(ui: &mut Ui<Command>, b: &Browser, p: &Layout) {
    let f = &b.folder;
    ui.fill(p.side, PANEL, 0.);
    let [_, brand, all, folders, _] = column(
        pad(p.side, 12.),
        6.,
        [Fixed(30.), Fixed(52.), Fixed(34.), Fixed(34.), Weight(1.)],
    );
    let [logo, title] = row(pad(brand, 10.), 9., [Fixed(24.), Weight(1.)]);
    ui.icon(Icon::Folder, logo, ACCENT);
    ui.label(1, title, "Files", 20., TEXT, true, Left);
    for (id, r, label, action, on) in [
        (7, all, "All items", Command::ShowAll, !f.folders_only),
        (8, folders, "Folders", Command::Folders, f.folders_only),
    ] {
        control(
            ui,
            id,
            r,
            Control::choice(label, on, action),
            if on { ACTIVE } else { PANEL },
        );
        ui.text(
            pad(r, 13.),
            label,
            13.,
            if on { TEXT } else { MUTED },
            on,
            Left,
        );
    }

    let dropping = b.drag.dragging() && f.pins.len() < PIN_LIMIT;
    ui.quad(
        p.pins,
        if dropping { ACTIVE } else { SURFACE },
        10.,
        1.,
        if dropping { ACCENT } else { LINE },
    );
    let [head, slots, _] = column(pad(p.pins, 6.), 0., [Fixed(40.), Fixed(136.), Weight(1.)]);
    let [star, label] = row(pad(head, 7.), 7., [Fixed(16.), Weight(1.)]);
    ui.icon(Icon::Star, star, GOLD);
    ui.label(
        9,
        label,
        if dropping {
            "Drop to pin"
        } else {
            "Pinned here"
        },
        12.,
        TEXT,
        true,
        Left,
    );
    if f.pins.is_empty() {
        ui.text(slots, "Drag items here", 12., MUTED, false, Center);
    }
    for (&id, r) in f
        .pins
        .iter()
        .zip(column(slots, 0., [Weight(1.); PIN_LIMIT]))
    {
        let file = f.entry(id).unwrap();
        control(
            ui,
            id | (1 << 31),
            r,
            Control::button(&file.name, Command::Jump(id)),
            SURFACE,
        );
        let name = item_icon(ui, pad(r, 6.), file);
        ui.ellipsized_text(
            name,
            pin_name(f, &file.name, name.w),
            PIN_SIZE,
            TEXT,
            false,
            Left,
        );
    }
    let source = if b.is_sample() {
        "Sample library"
    } else {
        "Read only"
    };
    ui.label(
        10,
        Rect::new(22., p.side.bottom() - 42., p.side.w - 30., 36.),
        source,
        12.,
        MUTED,
        false,
        Left,
    );
}

fn toolbar(ui: &mut Ui<Command>, b: &Browser, p: &Layout) {
    let f = &b.folder;
    let [back, title, search] = row(
        p.title.inset(12.),
        10.,
        [Fixed(32.), Weight(1.), Fixed((p.title.w * 0.36).min(240.))],
    );
    control(
        ui,
        2,
        back,
        Control::button("Back", Command::Back).enabled(b.can_go_back()),
        LINE,
    );
    ui.icon(
        Icon::ChevronLeft,
        back.inset(8.),
        if b.can_go_back() {
            TEXT
        } else {
            MUTED.opacity(0.45)
        },
    );
    ui.ellipsized_label(4, title, &f.title, 20., TEXT, true, Left);
    ui.field(SEARCH, search, &f.query, "Search this folder");
    let [name, kind, size] = columns(Rect {
        w: p.list.w,
        ..p.headings
    });
    for (id, r, key, text, align) in [
        (11, name, Sort::Name, "Name", Left),
        (12, kind, Sort::Kind, "Kind", Left),
        (13, size, Sort::Size, "Size", Right),
    ] {
        let selected = key == f.sort;
        let (arrow, direction) = if !selected {
            ("", "")
        } else if f.descending {
            (" ↓", ", descending")
        } else {
            (" ↑", ", ascending")
        };
        // Leave space around each heading for its focus ring. The final
        // column uses the right margin to keep the size values aligned.
        let mut hit = r.translated(-6., 0.);
        if align == Right {
            hit.w += 12.;
        }
        control(
            ui,
            id,
            hit,
            Control::choice(
                format!("Sort by {text}{direction}"),
                selected,
                Command::Sort(key),
            ),
            SURFACE,
        );
        ui.text(
            pad(hit, 6.),
            format!("{text}{arrow}"),
            12.,
            if selected { ACCENT } else { MUTED },
            true,
            align,
        );
    }
    ui.fill(Rect::new(p.list.x, p.list.y - 1., p.list.w, 1.), LINE, 0.);
}

fn size(bytes: u64) -> String {
    let n = bytes as f64;
    match bytes {
        0..=999 => format!("{bytes} B"),
        1_000..=999_999 => format!("{:.0} KB", n / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} MB", n / 1e6),
        _ => format!("{:.1} GB", n / 1e9),
    }
}

fn footer(ui: &mut Ui<Command>, b: &Browser, p: &Layout) {
    let f = &b.folder;
    ui.fill(Rect { h: 1., ..p.footer }, LINE, 0.);
    let [count, reveal, pin, open] = row(
        p.footer.inset(9.),
        7.,
        [Weight(1.), Fixed(76.), Fixed(70.), Fixed(75.)],
    );
    let total = if f.len() >= 1000 {
        format!("{},{:03}", f.len() / 1000, f.len() % 1000)
    } else {
        f.len().to_string()
    };
    ui.label(
        14,
        count,
        format!("{total} {}", if f.len() == 1 { "item" } else { "items" }),
        12.,
        MUTED,
        false,
        Left,
    );
    let visible = f
        .selected_row()
        .is_some_and(|i| b.list.visible(0).contains(&i));
    if !visible && f.selected.is_some() {
        ui.button(15, reveal, "Reveal", Command::Reveal, style(PANEL, ACCENT));
    }
    let pinned = f.active().is_some_and(|id| f.pins.contains(&id));
    let can_pin = f.active().is_some() && (pinned || f.pins.len() < PIN_LIMIT);
    ui.button_enabled(
        16,
        pin,
        if pinned { "Unpin" } else { "Pin" },
        Command::Pin,
        style(LINE, TEXT),
        can_pin,
    );
    ui.button_enabled(
        17,
        open,
        "Open",
        Command::Open,
        style(Color::rgb(0x2a60ab), TEXT),
        b.can_open(),
    );
}

pub fn draw(ui: &mut Ui<Command>, b: &Browser) {
    let p = Layout::new(ui.bounds());
    let f = &b.folder;
    ui.fill(ui.bounds(), SURFACE, 0.);
    sidebar(ui, b, &p);
    toolbar(ui, b, &p);
    ui.with_clip(p.list, |ui| {
        if f.len() == 0 {
            let message = if f.count() == 0 {
                "Empty folder"
            } else {
                "No matching items"
            };
            ui.label(18, p.list, message, 15., MUTED, false, Center);
        }
        for (id, r) in b.rows() {
            let entry = f.entry(id).unwrap();
            let chosen = f.selected == Some(id);
            let description = format!("{}, {}", entry.name, entry.kind);
            control(
                ui,
                id,
                r,
                Control::choice(description, chosen, Command::Select(id)),
                if chosen { ACTIVE } else { SURFACE },
            );
            let [mut name, kind, bytes] = columns(r);
            if f.pins.contains(&id) {
                name.w -= 24.;
                ui.icon(Icon::Star, Rect::new(name.right(), r.y, 15., r.h), GOLD);
            }
            item(ui, name, entry, chosen);
            let meta = if chosen { TEXT } else { MUTED };
            ui.text(kind, entry.kind, 12., meta, false, Left);
            if entry.folder() {
                ui.icon(
                    Icon::ChevronRight,
                    Rect::new(bytes.right() - 14., r.y, 14., r.h),
                    meta,
                );
            } else {
                ui.text(bytes, size(entry.bytes), 12., meta, false, Right);
            }
        }
    });
    if let Some(thumb) = p.thumb(b) {
        ui.fill(thumb, MUTED.opacity(0.6), 2.5);
    }
    footer(ui, b, &p);
    if let Some(sample) = b.drag.sample().filter(|s| s.dragging)
        && let Some(entry) = b.held.and_then(|id| f.entry(id))
    {
        let [x, y] = sample.position;
        let ghost = Rect::new(x, y, 194., ROW);
        ui.quad(ghost, PANEL, 8., 1., ACCENT);
        item(ui, pad(ghost, 9.), entry, true);
    }
}
