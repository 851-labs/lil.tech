use crate::{Command, FIND, Page, Playground, RESET, pages};
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{
    Align, ButtonFace, Color, Control, Icon, Rect, Symbol, SymbolWeight, SystemStyle, Ui,
};

fn portable() -> SystemStyle {
    let text = Color::rgb(0xf2f3f6);
    let blue = Color::rgb(0x60a5ff);
    SystemStyle {
        window: Color::rgb(0x202125),
        content: Color::rgb(0x181a1e),
        control: Color::rgb(0x282b31),
        text,
        secondary: Color::rgb(0xa9b0bc),
        separator: text.opacity(0.16),
        accent: blue,
        selection: Color::rgb(0x1766be),
        selected_text: text,
        blue,
        green: Color::rgb(0x62d47a),
        orange: Color::rgb(0xffad4b),
        purple: Color::rgb(0xc68cf7),
        red: Color::rgb(0xff766d),
        yellow: Color::rgb(0xffda60),
        focus: blue,
        body: 13.,
        caption: 11.,
        dark: true,
        ..Default::default()
    }
}

fn sidebar_width(bounds: Rect) -> f32 {
    (bounds.w * 0.24).round().clamp(210., 268.)
}

pub fn viewport(bounds: Rect) -> Rect {
    let side = sidebar_width(bounds);
    Rect::new(side, 86., bounds.w - side, (bounds.h - 86.).max(0.))
}

pub fn draw(app: &Playground, ui: &mut Ui<Command>) {
    let s = ui.system_style().unwrap_or_else(portable);
    let bounds = ui.bounds();
    let side = sidebar_width(bounds);
    let [navigation, detail] = row(bounds, 0., [Fixed(side), Weight(1.)]);
    ui.fill(
        bounds,
        s.window.mix(s.text, if s.dark { 0. } else { 0.028 }),
        0.,
    );
    sidebar(app, ui, navigation, s);
    let edge = if s.increase_contrast {
        s.secondary
    } else {
        s.separator
    };
    ui.fill(Rect { w: 1., ..detail }, edge, 0.);
    if !app.page.matches(&app.query) {
        return empty(ui, detail, s);
    }

    let pad = if detail.w < 630. { 20. } else { 26. };
    let width = (detail.w - 2. * pad).min(840.);
    let x = detail.x + ((detail.w - width) / 2.).floor();
    let viewport = viewport(bounds);
    let cases = pages::cases(app.page);
    let index = app.sections.index;
    let head = Rect::new(x, 10., width, 66.);
    let [top, description] = column(head, 3., [Fixed(38.), Weight(1.)]);
    let [title, position, previous, next, reset] = row(
        top,
        6.,
        [Weight(1.), Fixed(70.), Fixed(34.), Fixed(34.), Fixed(104.)],
    );
    ui.label(4, title, app.page.name(), 24., s.text, true, Align::Left);
    ui.label(
        25,
        position,
        format!("{} of {}", index + 1, cases.len()),
        s.body,
        secondary(s),
        false,
        Align::Center,
    );
    // Scope the menu owner and actions to the current page so a stale
    // NSMenu cannot jump to an unrelated example after a page change.
    let owner = 30_000 + app.page.id() * 128;
    let entries = cases.iter().enumerate().map(|(i, case)| {
        lil_ui::MenuItem::new(owner + 1 + i as u32, case.title, Command::Jump(i)).radio(i == index)
    });
    ui.context_menu(owner, position, entries);
    for (id, slot, label, action, enabled, symbol) in [
        (
            23,
            previous,
            "Previous case",
            Command::PreviousCase,
            index > 0,
            "chevron.up",
        ),
        (
            24,
            next,
            "Next case",
            Command::NextCase,
            index + 1 < cases.len(),
            "chevron.down",
        ),
    ] {
        ui.system_button(
            id,
            slot,
            Control::button(label, action).enabled(enabled),
            ButtonFace::Symbol(symbol),
        );
    }
    ui.system_button(
        RESET,
        reset,
        Control::button("Reset page", Command::Reset).enabled(app.changed()),
        ButtonFace::Push,
    );
    ui.ellipsized_label(
        5,
        description,
        app.page.description(),
        s.body,
        secondary(s),
        false,
        Align::Left,
    );
    ui.fill(Rect::new(detail.x, viewport.y - 1., detail.w, 1.), edge, 0.);

    let panel = if s.dark {
        s.control.mix(s.text, 0.055)
    } else {
        s.control
    };
    let source = if s.dark {
        s.content.mix(Color::rgb(0), 0.24)
    } else {
        s.content.mix(s.text, 0.055)
    };
    let sample = if app.page == Page::Colors {
        s
    } else {
        SystemStyle {
            control: panel,
            secondary: secondary(s),
            ..s
        }
    };
    ui.with_clip(viewport, |ui| {
        let mut y = viewport.y + 10. - app.sections.offset.round();
        for (i, case) in cases.iter().enumerate() {
            if y >= viewport.bottom() {
                break;
            }
            let base = 9000 + i as u32 * 10;
            let title = Rect::new(x, y, width, 24.);
            y += case.stride();
            if y < viewport.y {
                continue;
            }

            let [heading, copy] = row(title, 12., [Weight(1.), Fixed(94.)]);
            if i == index {
                ui.fill(
                    Rect::new(heading.x - 10., heading.y + 4., 3., 16.),
                    s.accent,
                    1.5,
                );
            }
            ui.ellipsized_label(base, heading, case.title, 16., s.text, true, Align::Left);
            if copy.y >= viewport.y && copy.bottom() <= viewport.bottom() {
                let name = if app.copied == Some((app.page, i)) {
                    "Copied"
                } else {
                    "Copy code"
                };
                ui.system_button(
                    base + 8,
                    copy,
                    Control::button(name, Command::Copy(i)),
                    ButtonFace::Push,
                );
            }
            let card = Rect::new(
                x,
                title.y + 30.,
                width,
                case.height + 24. + case.source_height(),
            );
            let area = Rect::new(x + 16., card.y + 12., width - 32., case.height);
            let code = Rect::new(x, area.bottom() + 12., width, case.source_height());
            ui.quad(card, panel, 12., 1., edge);
            ui.with_clip(code, |ui| ui.quad(card, source, 12., 1., edge));
            ui.fill(Rect { h: 1., ..code }, edge, 0.);
            ui.with_clip(area, |ui| pages::draw(app, ui, area, sample, i));
            snippet(ui, 20_000 + 128 * i as u32, case.code, code, s);
        }
    });
    if let Some(thumb) = app.sections.thumb(app.page) {
        ui.fill(
            thumb,
            s.text.opacity(if s.increase_contrast { 0.65 } else { 0.3 }),
            3.,
        );
    }
}

fn snippet(ui: &mut Ui<Command>, id: u32, text: &str, area: Rect, s: SystemStyle) {
    let width = area.w - 60.;
    let size = if width < 500. { 13. } else { 14. };
    for (i, line) in text.lines().enumerate() {
        let y = area.y + 10. + i as f32 * 18.;
        let number = Rect::new(area.x + 12., y, 16., 18.);
        ui.monospace(number, (i + 1).to_string(), 11., s.secondary, Align::Right);
        let r = Rect::new(area.x + 44., y, width, 18.);
        let ink = if line.trim_start().starts_with("//") {
            secondary(s)
        } else {
            s.text
        };
        ui.monospace_label(id + i as u32, r, line, size, ink, Align::Left);
    }
}

fn secondary(s: SystemStyle) -> Color {
    if s.increase_contrast {
        s.text
    } else {
        s.secondary.mix(s.text, 0.2)
    }
}

fn sidebar(app: &Playground, ui: &mut Ui<Command>, bounds: Rect, s: SystemStyle) {
    let background = if s.dark {
        s.window.mix(s.text, 0.04)
    } else {
        s.window.mix(Color::rgb(0x343747), 0.09)
    };
    ui.fill(bounds, background, 0.);
    ui.label(
        6,
        Rect::new(86., 8., bounds.w - 96., 28.),
        "UI Playground",
        14.,
        s.text,
        true,
        Align::Left,
    );
    ui.search(
        FIND,
        Rect::new(12., 52., bounds.w - 24., 34.),
        &app.query,
        "Find a component",
    );

    let row_height = ((bounds.h - 216.) / Page::ALL.len() as f32)
        .floor()
        .clamp(27., 38.);
    let mut y = 92.;
    let mut previous = "";
    let mut count = 0;
    for page in app.visible() {
        if page.group() != previous {
            previous = page.group();
            ui.text(
                Rect::new(22., y + 6., bounds.w - 32., 18.),
                previous,
                s.caption.max(11.),
                secondary(s),
                true,
                Align::Left,
            );
            y += 27.;
        }
        let r = Rect::new(10., y, bounds.w - 20., row_height - 1.);
        let selected = page == app.page;
        let action = Control::choice(page.name(), selected, Command::Open(page));
        ui.custom(page.id(), r, action, move |scene, state| {
            let fill = if selected { s.selection } else { background };
            let focus = if state.input.focused { 2. } else { 0. };
            scene.quad(r, state.background(fill), 8., focus, s.focus);
        });
        let icon = Rect::new(r.x + 10., r.y + (r.h - 17.) * 0.5, 17., 17.);
        let text = Rect::new(r.x + 36., r.y, r.w - 44., r.h);
        let tint = if selected { s.selected_text } else { s.accent };
        ui.symbol(
            Symbol::new(page.symbol())
                .weight(SymbolWeight::Medium)
                .fallback(Icon::ChevronRight),
            icon,
            tint,
        );
        ui.ellipsized_text(
            text,
            page.name(),
            s.body,
            if selected { s.selected_text } else { s.text },
            selected,
            Align::Left,
        );
        y += row_height;
        count += 1;
    }
    let footer = Rect::new(20., bounds.bottom() - 32., bounds.w - 40., 20.);
    let caption = if count == 1 {
        "1 component".into()
    } else {
        format!("{count} components")
    };
    ui.label(
        7,
        footer,
        caption,
        s.caption.max(11.),
        secondary(s),
        false,
        Align::Left,
    );
}

fn empty(ui: &mut Ui<Command>, detail: Rect, s: SystemStyle) {
    let center = detail.x + detail.w * 0.5;
    let y = detail.y + detail.h * 0.5;
    ui.symbol(
        Symbol::new("magnifyingglass").fallback(Icon::Search),
        Rect::new(center - 18., y - 69., 36., 36.),
        s.secondary,
    );
    ui.label(
        9,
        Rect::new(detail.x, y - 17., detail.w, 25.),
        "No matching components",
        17.,
        s.text,
        true,
        Align::Center,
    );
    ui.system_button(
        3,
        Rect::new(center - 61., y + 25., 122., 32.),
        Control::button("Clear search", Command::ClearFilter),
        ButtonFace::Push,
    );
}
