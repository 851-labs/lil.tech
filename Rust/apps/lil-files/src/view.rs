//! The list clip is shared by drawing, hit testing and accessibility.
use crate::browser::{Browser, Command, ROW};
use crate::folder::{Entry, Folder, PIN_LIMIT, Sort};
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{
    Align::{Center, Left, Right},
    ButtonFace, Color, Control, Icon, Rect, Symbol, SystemStyle, Ui,
};

const BACK: u32 = 2;
pub const SEARCH: u32 = 3;
const REVEAL: u32 = 15;
const PIN: u32 = 16;
const OPEN: u32 = 17;
const PIN_SIZE: f32 = 12.;

fn portable_style() -> SystemStyle {
    SystemStyle {
        window: Color::rgb(0x202631),
        content: Color::rgb(0x171c24),
        text: Color::rgb(0xf2f5fa),
        secondary: Color::rgb(0x9ba9bb),
        separator: Color::rgb(0x303845),
        accent: Color::rgb(0x79baff),
        selection: Color::rgb(0x274976),
        selected_text: Color::rgb(0xffffff),
        blue: Color::rgb(0x79baff),
        green: Color::rgb(0x7bdbbb),
        orange: Color::rgb(0xffb05e),
        purple: Color::rgb(0xc0a4ff),
        red: Color::rgb(0xff8987),
        focus: Color::rgb(0x79baff),
        body: 13.,
        caption: 11.,
        dark: true,
        ..SystemStyle::default()
    }
}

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
            [
                Fixed((bounds.w * 0.22).round().clamp(168., 236.)),
                Weight(1.),
            ],
        );
        // Fit eight complete rows at minimum height and thirteen at launch.
        let (bar, gap, actions) = if bounds.h < 500. {
            (60., 4., 52.)
        } else {
            (66., 8., 64.)
        };
        let [title, headings, _, body, _, footer] = column(
            main,
            0.,
            [
                Fixed(bar),
                Fixed(32.),
                Fixed(gap),
                Weight(1.),
                Fixed(gap),
                Fixed(actions),
            ],
        );
        let [_, list, rail] = row(body, 0., [Fixed(12.), Weight(1.), Fixed(12.)]);
        let pins = Rect::new(
            side.x + 10.,
            side.y + 170.,
            side.w - 20.,
            (side.h - 240.).clamp(0., 180.),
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
        Some(Rect::new(r.x + 3., y, 6., height))
    }
}

// Keep the interactive background live between layout passes. Each caller
// draws its own icons and text over it using the same layout as the list.
fn control(
    ui: &mut Ui<Command>,
    id: u32,
    r: Rect,
    control: Control<Command>,
    fill: Color,
    s: &SystemStyle,
) {
    let focus = if fill == s.selection {
        s.selected_text.opacity(0.75)
    } else {
        s.focus
    };
    let light = !s.dark;
    let ink = s.text;
    ui.custom(id, r, control, move |scene, state| {
        let border = if state.input.focused { 2. } else { 0. };
        let background = if light && state.highlight > 0. {
            fill.mix(ink, state.highlight * 0.55)
        } else {
            state.background(fill)
        };
        scene.quad(state.rect, background, 7., border, focus);
    });
}

fn columns(r: Rect) -> [Rect; 3] {
    // The active sort and its direction stay visible even at minimum width.
    let kind = (r.w * 0.2).round().clamp(80., 200.);
    let size = (r.w * 0.16).round().clamp(84., 136.);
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

fn item_icon(
    ui: &mut Ui<Command>,
    r: Rect,
    entry: &Entry,
    selected: bool,
    s: &SystemStyle,
) -> Rect {
    let (symbol, color) = match entry.kind {
        "Folder" => ("folder.fill", s.blue),
        "PDF" => ("doc.richtext", s.red),
        "Table" => ("tablecells", s.green),
        "Image" => ("photo.fill", s.purple),
        "Audio" => ("waveform", s.orange),
        "Video" => ("film", s.purple),
        "Text" => ("doc.text", s.secondary),
        "Archive" => ("archivebox.fill", s.orange),
        "Link" => ("link", s.blue),
        _ => ("doc", s.secondary),
    };
    let fallback = if entry.folder() {
        Icon::Folder
    } else {
        Icon::File
    };
    let [icon, name] = row(r, 9., [Fixed(19.), Weight(1.)]);
    ui.symbol(
        Symbol::new(symbol).fallback(fallback),
        icon,
        if selected { s.selected_text } else { color },
    );
    name
}

fn item(ui: &mut Ui<Command>, r: Rect, entry: &Entry, selected: bool, s: &SystemStyle) {
    let name = item_icon(ui, r, entry, selected, s);
    let text = if selected { s.selected_text } else { s.text };
    ui.ellipsized_text(name, &entry.name, s.body, text, false, Left);
}

fn sidebar(ui: &mut Ui<Command>, b: &Browser, p: &Layout, s: &SystemStyle) {
    let f = &b.folder;
    let surface = s.window.mix(s.text, 0.04);
    ui.fill(p.side, surface, 0.);
    ui.fill(
        Rect::new(p.side.right() - 1., p.side.y, 1., p.side.h),
        s.separator,
        0.,
    );
    // Leave the top of the source list clear for the system window buttons.
    let [_, heading, all, folders] = column(
        pad(p.side, 10.),
        2.,
        [Fixed(46.), Fixed(28.), Fixed(34.), Fixed(34.)],
    );
    ui.label(
        1,
        pad(heading, 10.),
        "Browse",
        s.caption,
        s.secondary,
        true,
        Left,
    );
    let highlight = surface.mix(s.text, if s.dark { 0.15 } else { 0.08 });
    for (id, r, label, icon, action, on) in [
        (
            7,
            all,
            "All items",
            Symbol::new("square.stack.3d.up").fallback(Icon::File),
            Command::ShowAll,
            !f.folders_only,
        ),
        (
            8,
            folders,
            "Folders",
            Symbol::new("folder").fallback(Icon::Folder),
            Command::Folders,
            f.folders_only,
        ),
    ] {
        control(
            ui,
            id,
            r,
            Control::choice(label, on, action),
            if on { highlight } else { surface },
            s,
        );
        let [glyph, name] = row(pad(r, 10.), 9., [Fixed(18.), Weight(1.)]);
        ui.symbol(icon, glyph, s.accent);
        ui.text(name, label, s.body, s.text, on && s.increase_contrast, Left);
    }

    pins(ui, b, p.pins, surface, s);
    let (source, symbol) = if b.is_sample() {
        ("Sample library", "books.vertical")
    } else {
        ("Read only", "lock")
    };
    let source_rect = Rect::new(p.side.x + 20., p.footer.y, p.side.w - 32., p.footer.h);
    let [icon, text] = row(source_rect, 9., [Fixed(17.), Weight(1.)]);
    ui.symbol(
        Symbol::new(symbol).fallback(Icon::Folder),
        icon,
        s.secondary,
    );
    ui.label(10, text, source, s.caption + 1., s.secondary, false, Left);
}

fn pins(ui: &mut Ui<Command>, b: &Browser, area: Rect, surface: Color, s: &SystemStyle) {
    let f = &b.folder;
    let full = f.pins.len() == PIN_LIMIT;
    let dropping = b.drag.dragging() && !full && b.held.is_some_and(|id| !f.pins.contains(&id));
    let background = if dropping {
        let tint = surface.mix(s.accent, 0.1);
        ui.quad(area, tint, 9., 1., s.accent);
        tint
    } else {
        surface
    };
    let [head, slots] = column(area, 0., [Fixed(30.), Fixed(34. * PIN_LIMIT as f32)]);
    let title = if dropping {
        "Drop to pin"
    } else if full {
        "Pinned here (full)"
    } else {
        "Pinned here"
    };
    ui.label(
        9,
        pad(head, 10.),
        title,
        s.caption,
        if dropping { s.accent } else { s.secondary },
        true,
        Left,
    );
    if f.pins.is_empty() {
        let [first] = column(slots, 0., [Fixed(34.)]);
        let [icon, hint] = row(pad(first, 10.), 9., [Fixed(18.), Weight(1.)]);
        ui.symbol(Symbol::new("pin").fallback(Icon::Star), icon, s.secondary);
        ui.text(hint, "Drag items here", PIN_SIZE, s.secondary, false, Left);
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
            background,
            s,
        );
        let name = item_icon(ui, pad(r, 10.), file, false, s);
        ui.ellipsized_text(
            name,
            pin_name(f, &file.name, name.w),
            PIN_SIZE,
            s.text,
            false,
            Left,
        );
    }
}

fn toolbar(ui: &mut Ui<Command>, b: &Browser, p: &Layout, s: &SystemStyle) {
    let f = &b.folder;
    let [back, title, search] = row(
        p.title.inset(16.),
        12.,
        [
            Fixed(36.),
            Weight(1.),
            Fixed((p.title.w * 0.36).round().clamp(180., 240.)),
        ],
    );
    ui.system_button(
        BACK,
        back,
        Control::button("Back", Command::Back).enabled(b.can_go_back()),
        ButtonFace::Symbol("chevron.left"),
    );
    ui.ellipsized_label(4, title, &f.title, s.body + 5., s.text, true, Left);
    ui.search(SEARCH, search, &f.query, "Search this folder");
    let [name, kind, size] = columns(Rect {
        x: p.list.x,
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
        let mut hit = r.translated(-8., 0.);
        if align == Right {
            hit.w += 16.;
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
            s.content,
            s,
        );
        if key != Sort::Name {
            ui.fill(
                Rect::new(hit.x, hit.y + 8., 1., hit.h - 16.),
                s.separator,
                0.,
            );
        }
        let ink = if selected { s.text } else { s.secondary };
        let caption = s.caption + 1.;
        if selected && ui.system_style().is_some() {
            let [label, indicator] = row(pad(hit, 8.), 4., [Weight(1.), Fixed(11.)]);
            let symbol = if f.descending {
                "chevron.down"
            } else {
                "chevron.up"
            };
            ui.symbol(Symbol::new(symbol), indicator, ink);
            ui.text(label, text, caption, ink, true, align);
        } else {
            ui.text(
                pad(hit, 8.),
                format!("{text}{arrow}"),
                caption,
                ink,
                true,
                align,
            );
        }
    }
    ui.fill(
        Rect::new(p.headings.x, p.headings.bottom() - 1., p.headings.w, 1.),
        s.separator,
        0.,
    );
}

fn size(bytes: u64) -> String {
    let n = bytes as f64;
    match bytes {
        0..=999 => format!("{bytes} B"),
        1_000..=999_999 => format!("{:.0} KB", n / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} MB", n / 1e6),
        _ if n < 1e12 => format!("{:.1} GB", n / 1e9),
        _ if n < 1e15 => format!("{:.1} TB", n / 1e12),
        _ if n < 1e18 => format!("{:.1} PB", n / 1e15),
        _ => format!("{:.1} EB", n / 1e18),
    }
}

fn footer(ui: &mut Ui<Command>, b: &Browser, p: &Layout, s: &SystemStyle) {
    let f = &b.folder;
    ui.fill(Rect { h: 1., ..p.footer }, s.separator, 0.);
    let [_, actions, _] = column(pad(p.footer, 16.), 0., [Weight(1.), Fixed(32.), Weight(1.)]);
    let [count, reveal, pin, open] = row(
        actions,
        8.,
        [Weight(1.), Fixed(76.), Fixed(68.), Fixed(76.)],
    );
    let mut total = f.len().to_string();
    let mut end = total.len();
    while end > 3 {
        end -= 3;
        total.insert(end, ',');
    }
    total.push_str(if f.len() == 1 { " item" } else { " items" });
    let hidden = f
        .selected
        .filter(|&id| f.row(id).is_none_or(|i| !b.list.visible(0).contains(&i)));
    if hidden.is_some() {
        total.push_str(if f.active().is_some() {
            " · 1 selected"
        } else {
            " · Selection hidden"
        });
    }
    ui.ellipsized_label(14, count, total, s.caption + 1., s.secondary, false, Left);
    if let Some(id) = hidden {
        ui.system_button(
            REVEAL,
            reveal,
            Control::button("Reveal", Command::Reveal),
            ButtonFace::Push,
        );
        ui.context_item_for(id, p.list, REVEAL, Some("scope"));
    }
    let pinned = f.active().is_some_and(|id| f.pins.contains(&id));
    let can_pin = f.active().is_some() && (pinned || f.pins.len() < PIN_LIMIT);
    ui.system_button(
        PIN,
        pin,
        Control::button(if pinned { "Unpin" } else { "Pin" }, Command::Pin).enabled(can_pin),
        ButtonFace::Push,
    );
    ui.system_button(
        OPEN,
        open,
        Control::button("Open", Command::Open).enabled(b.can_open()),
        ButtonFace::Prominent,
    );
}

fn list(ui: &mut Ui<Command>, b: &Browser, p: &Layout, s: &SystemStyle) {
    let f = &b.folder;
    if f.len() == 0 {
        let (symbol, message) = if f.count() == 0 {
            (Symbol::new("folder").fallback(Icon::Folder), "Empty folder")
        } else {
            (
                Symbol::new("magnifyingglass").fallback(Icon::Search),
                "No matching items",
            )
        };
        let [_, icon, text, _] =
            column(p.list, 6., [Weight(1.), Fixed(34.), Fixed(26.), Weight(1.)]);
        ui.symbol(symbol, icon, s.secondary);
        ui.label(18, text, message, s.body + 1., s.secondary, true, Center);
    }
    let stripe = s.content.mix(s.text, if s.dark { 0.06 } else { 0.035 });
    for (id, r) in b.rows() {
        let entry = f.entry(id).unwrap();
        let chosen = f.selected == Some(id);
        let pinned = f.pins.contains(&id);
        let file_size = (!entry.folder()).then(|| size(entry.bytes));
        let mut description = format!("{}, {}", entry.name, entry.kind);
        if let Some(size) = &file_size {
            description.push_str(", ");
            description.push_str(size);
        }
        if pinned {
            description.push_str(", pinned");
        }
        let fill = if chosen {
            // The menu acts on the selection. Constrain it to the visible
            // part of that row, including while the list is scrolling.
            ui.context_item_for(id, r, OPEN, Some("folder"));
            ui.context_item_for(id, r, PIN, Some(if pinned { "pin.slash" } else { "pin" }));
            s.selection
        } else if f.row(id).is_some_and(|i| i % 2 != 0) {
            stripe
        } else {
            s.content
        };
        control(
            ui,
            id,
            r,
            Control::choice(description, chosen, Command::Select(id)),
            fill,
            s,
        );
        let [mut name, kind, bytes] = columns(r);
        name.w -= 12.;
        if pinned {
            name.w -= 22.;
            let pin = Rect::new(name.right() + 4., r.y, 14., r.h);
            ui.symbol(
                Symbol::new("pin.fill").fallback(Icon::Star),
                pin,
                if chosen { s.selected_text } else { s.accent },
            );
        }
        item(ui, name, entry, chosen, s);
        let meta = if chosen { s.selected_text } else { s.secondary };
        ui.text(kind, entry.kind, s.body, meta, false, Left);
        if let Some(size) = file_size {
            ui.text(bytes, size, s.body, meta, false, Right);
        } else {
            ui.symbol(
                Symbol::new("chevron.right").fallback(Icon::ChevronRight),
                Rect::new(bytes.right() - 10., r.y, 10., r.h),
                meta,
            );
        }
    }
}

pub fn draw(ui: &mut Ui<Command>, b: &Browser) {
    let p = Layout::new(ui.bounds());
    let mut s = ui.system_style().unwrap_or_else(portable_style);
    s.caption = s.caption.max(11.);
    if s.increase_contrast {
        s.secondary = s.text;
        s.separator = s.text.opacity(0.55);
    }
    ui.fill(ui.bounds(), s.content, 0.);
    sidebar(ui, b, &p, &s);
    toolbar(ui, b, &p, &s);
    ui.with_clip(p.list, |ui| list(ui, b, &p, &s));
    if let Some(thumb) = p.thumb(b) {
        ui.fill(thumb, s.secondary.opacity(0.7), 3.);
    }
    footer(ui, b, &p, &s);
    if let Some(sample) = b.drag.sample().filter(|s| s.dragging)
        && let Some(entry) = b.held.and_then(|id| b.folder.entry(id))
    {
        let [x, y] = sample.position;
        let ghost = Rect::new(x, y, 194., ROW);
        ui.quad(ghost, s.window, 8., 1., s.accent);
        item(ui, pad(ghost, 9.), entry, false, &s);
    }
}
