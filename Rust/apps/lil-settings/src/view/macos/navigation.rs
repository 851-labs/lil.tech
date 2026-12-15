//! The compact window shows one form. With enough width the same
//! preferences live in a searchable source list and detail pane.
use super::*;
use crate::model::Page;
use lil_ui::{Icon, Symbol, SymbolWeight};

const BACK: u32 = 30;
const FORWARD: u32 = 31;
const SIDEBAR: u32 = 40;
const ROW: u32 = 60;

impl Page {
    fn badge(self, s: SystemStyle) -> (&'static str, Color) {
        match self {
            Self::General => ("gear", Color::rgb(0x909097)),
            Self::Accessibility => ("accessibility", s.blue),
            Self::Appearance => ("circle.lefthalf.filled", Color::rgb(0x232325)),
            Self::Layout => ("rectangle.split.2x1", s.purple),
            Self::Organization => ("list.bullet", s.orange),
            Self::All => ("slider.horizontal.3", s.blue),
            Self::Changes => ("clock.arrow.circlepath", s.green),
            Self::About => ("laptopcomputer", Color::rgb(0x909097)),
        }
    }
}

fn badge(ui: &mut Ui<Command>, p: Page, r: Rect, s: SystemStyle) {
    let (name, tint) = p.badge(s);
    let radius = r.w * 0.24;
    ui.fill(r.translated(0., 1.), Color::rgb(0).opacity(0.13), radius);
    ui.quad(r, tint, radius, 0.6, Color::rgb(0xffffff).opacity(0.22));
    ui.symbol(
        Symbol::new(name).weight(SymbolWeight::Medium),
        r.inset((r.w * 0.11).round()),
        Color::rgb(0xffffff),
    );
}

pub(super) fn draw(app: &Settings, ui: &mut Ui<Command>, s: SystemStyle) {
    let b = ui.bounds();
    let side = (b.w * 0.314).round().clamp(202., 260.);
    let [source, detail] = row(b, 0., [Fixed(side), Weight(1.)]);
    let page = app.current();
    let strong = s.increase_contrast || app.prefs.contrast;
    let panel = if s.dark {
        s.content.mix(Color::rgb(0xffffff), 0.065)
    } else {
        s.content.mix(Color::rgb(0), 0.032)
    };
    ui.fill(detail, s.content, 0.);
    sidebar(app, ui, s, source);
    ui.fill(
        Rect { w: 1., ..detail },
        if strong { s.secondary } else { s.separator },
        0.,
    );
    let back = Rect::new(detail.x + 10., 8., 36., 36.);
    ui.system_button(
        BACK,
        back,
        Control::button("Back", Command::Back).enabled(!app.back.is_empty()),
        ButtonFace::Symbol("chevron.left"),
    );
    ui.system_button(
        FORWARD,
        back.translated(38., 0.),
        Control::button("Forward", Command::Forward).enabled(!app.forward.is_empty()),
        ButtonFace::Symbol("chevron.right"),
    );
    let w = (detail.w - 40.).min(620.);
    let area = Rect::new(detail.x + ((detail.w - w) / 2.).floor(), 64., w, b.h - 84.);
    match page {
        Page::General => general(ui, area, s, panel, app),
        Page::About => about(ui, area, s, panel),
        _ => {
            let [header, body, footer] = column(area, 10., [Fixed(44.), Weight(1.), Fixed(32.)]);
            let [heading, changed] = row(header, 12., [Weight(1.), Fixed(154.)]);
            let title = if !app.search.is_empty() {
                "Search Results"
            } else {
                page.name()
            };
            let all = matches!(page, Page::All | Page::Changes);
            ui.ellipsized_label(
                HEADING,
                if all { heading } else { header },
                title,
                20.,
                s.text,
                true,
                Align::Left,
            );
            if all {
                ui.system_switch(
                    CHANGED,
                    changed,
                    "Changed only",
                    app.changed_only,
                    Command::ChangedOnly,
                );
            }
            let rows = app
                .visible()
                .into_iter()
                .filter(|i| page.includes(*i))
                .collect();
            form(app, ui, s, body, footer, rows);
        }
    }
}

fn sidebar(app: &Settings, ui: &mut Ui<Command>, s: SystemStyle, r: Rect) {
    use Page::*;
    let bg = if s.dark {
        s.window.mix(Color::rgb(0xffffff), 0.035)
    } else {
        s.window.mix(Color::rgb(0x3e404a), 0.10)
    };
    ui.fill(r, bg, 0.);
    ui.search(
        SEARCH,
        Rect::new(10., 60., r.w - 20., 30.),
        &app.search,
        "Search settings",
    );
    let height = if app.prefs.compact { 29. } else { 32. };
    let mut y = 96.;
    for page in [
        General,
        Accessibility,
        Appearance,
        Layout,
        Organization,
        All,
        Changes,
        About,
    ] {
        if matches!(page, All | About) {
            y += 14.;
        }
        let rect = Rect::new(10., y, r.w - 20., height);
        let selected = app.current() == page;
        let selected_color = match app.prefs.theme {
            Theme::Ocean => s.selection,
            Theme::Pine => Color::rgb(0x087653),
            Theme::Plum => Color::rgb(0x8744ae),
        };
        ui.custom(
            SIDEBAR + page as u32,
            rect,
            Control::choice(page.name(), selected, Command::Open(page)),
            move |scene, state| {
                let focus = if state.input.focused { 2. } else { 0. };
                let fill = if selected { selected_color } else { bg };
                scene.quad(rect, state.background(fill), 8., focus, s.focus);
            },
        );
        badge(
            ui,
            page,
            Rect::new(rect.x + 9., y + (height - 20.) * 0.5, 20., 20.),
            s,
        );
        let ink = if selected { s.selected_text } else { s.text };
        ui.ellipsized_text(
            Rect::new(rect.x + 36., y, rect.w - 40., height),
            page.name(),
            s.body.max(13.),
            ink,
            selected,
            Align::Left,
        );
        y += height;
    }
}

fn general(ui: &mut Ui<Command>, area: Rect, s: SystemStyle, panel: Color, app: &Settings) {
    use Page::*;
    let h = (area.h * 0.35).round().min(164.);
    let hero = Rect { h, ..area };
    let contrast = app.prefs.contrast || s.increase_contrast;
    let border = if contrast { 1. } else { 0. };
    ui.quad(hero, panel, 13., border, s.secondary);
    let mid = hero.x + hero.w * 0.5;
    let y = hero.y + ((hero.h - 116.) / 2.).floor();
    badge(ui, General, Rect::new(mid - 24., y, 48., 48.), s);
    ui.label(
        HEADING,
        Rect::new(area.x, y + 57., area.w, 28.),
        "General",
        22.,
        s.text,
        true,
        Align::Center,
    );
    let ink = if contrast { s.text } else { s.secondary };
    for (i, label) in [
        "Customize the appearance and layout of Settings.",
        "Changes last until you close the window.",
    ]
    .into_iter()
    .enumerate()
    {
        ui.label(
            80 + i as u32,
            Rect::new(area.x, y + 85. + i as f32 * 16., area.w, 16.),
            label,
            s.body.min(13.),
            ink,
            false,
            Align::Center,
        );
    }
    let row_h =
        ((area.h - h - 30.) / 6.).floor().min(50.) - if app.prefs.compact { 5. } else { 0. };
    let mut y = hero.bottom() + 10.;
    for group in [
        &[About, Appearance, Accessibility][..],
        &[Layout, Organization],
        &[All],
    ] {
        let box_rect = Rect::new(area.x, y, area.w, row_h * group.len() as f32);
        ui.quad(box_rect, panel, 13., border, s.secondary);
        for (i, &page) in group.iter().enumerate() {
            let r = Rect::new(area.x, y, area.w, row_h);
            if i > 0 {
                ui.fill(
                    Rect::new(r.x + 10., y, r.w - 20., 1.),
                    if contrast { s.secondary } else { s.separator },
                    0.,
                );
            }
            ui.custom(
                ROW + page as u32,
                r,
                Control::button(page.name(), Command::Open(page)),
                move |scene, state| {
                    let focus = if state.input.focused { 2. } else { 0. };
                    let hot = if state.input.pressed {
                        0.13
                    } else if state.input.hovered {
                        0.055
                    } else {
                        0.
                    };
                    scene.quad(r.inset(1.), s.text.opacity(hot), 11., focus, s.focus);
                },
            );
            badge(
                ui,
                page,
                Rect::new(r.x + 13., r.y + (r.h - 22.) * 0.5, 22., 22.),
                s,
            );
            ui.text(
                Rect::new(r.x + 47., r.y, r.w - 76., r.h),
                page.name(),
                s.body.max(13.),
                s.text,
                false,
                Align::Left,
            );
            ui.symbol(
                Symbol::new("chevron.right")
                    .weight(SymbolWeight::Bold)
                    .fallback(Icon::ChevronRight),
                Rect::new(r.right() - 20., r.y + (r.h - 11.) * 0.5, 11., 11.),
                ink.opacity(0.72),
            );
            y += row_h;
        }
        y += 10.;
    }
}

fn about(ui: &mut Ui<Command>, area: Rect, s: SystemStyle, panel: Color) {
    ui.fill(Rect { h: 172., ..area }, panel, 13.);
    badge(
        ui,
        Page::About,
        Rect::new(area.x + area.w * 0.5 - 26., area.y + 26., 52., 52.),
        s,
    );
    ui.label(
        HEADING,
        Rect::new(area.x, area.y + 86., area.w, 30.),
        "Settings",
        22.,
        s.text,
        true,
        Align::Center,
    );
    ui.label(
        80,
        Rect::new(area.x, area.y + 119., area.w, 22.),
        "A lil.tech demo for macOS",
        13.,
        s.secondary,
        false,
        Align::Center,
    );
    for (i, (key, value)) in [
        ("Preferences", "Stored in memory"),
        ("Search", "⌘F"),
        ("Back", "⌘["),
        ("Forward", "⌘]"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::new(area.x, area.y + 186. + 44. * i as f32, area.w, 44.);
        ui.fill(Rect { h: 1., ..r }, s.separator, 0.);
        ui.label(
            81 + 2 * i as u32,
            Rect { w: r.w * 0.5, ..r },
            key,
            s.body,
            s.text,
            false,
            Align::Left,
        );
        ui.label(
            82 + 2 * i as u32,
            Rect::new(r.x + r.w * 0.5, r.y, 0.5 * r.w, r.h),
            value,
            s.body,
            s.secondary,
            false,
            Align::Right,
        );
    }
}
