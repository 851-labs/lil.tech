//! The form shares its preferences, filter and control IDs with the portable layout.
use super::*;
use lil_ui::{ButtonFace, Control, SystemStyle};
mod navigation;

pub(super) fn draw(app: &Settings, ui: &mut Ui<Command>, s: SystemStyle) {
    let b = ui.bounds();
    if b.w >= 620. {
        return navigation::draw(app, ui, s);
    }
    ui.fill(b, s.window, 0.);
    let w = b.w - 40.;
    let area = Rect::new(20., 48., w, b.h - 62.);
    let [tools, body, footer] = column(area, 14., [Fixed(32.), Weight(1.), Fixed(32.)]);
    let [find, changed] = row(tools, 18., [Weight(1.), Fixed(154.)]);
    ui.search(SEARCH, find, &app.search, "Search settings");
    ui.system_switch(
        CHANGED,
        changed,
        "Changed only",
        app.changed_only,
        Command::ChangedOnly,
    );
    form(app, ui, s, body, footer, app.visible());
}

fn form(
    app: &Settings,
    ui: &mut Ui<Command>,
    s: SystemStyle,
    body: Rect,
    footer: Rect,
    rows: Vec<Item>,
) {
    let prefs = app.prefs;
    let strong = prefs.contrast || s.increase_contrast;
    let tint = match prefs.theme {
        Theme::Ocean => s.blue,
        Theme::Pine => s.green,
        Theme::Plum => s.purple,
    };
    let text = if strong { s.text } else { s.secondary };
    let rule = if strong { s.secondary } else { s.separator };
    let count = rows.len();
    let unit = ((body.h - 10.) / count.max(1) as f32).floor().min(78.)
        - if prefs.compact { 10. } else { 0. };
    let height = |row: &Item| match row {
        Item::Theme => unit + 10.,
        Item::Switch(_) if !prefs.descriptions => unit - 16.,
        _ => unit,
    };

    if rows.is_empty() {
        let description = if app.changed_only && app.search.is_empty() {
            "All settings use their defaults."
        } else {
            "No matching settings"
        };
        ui.label(EMPTY, body, description, s.body, text, false, Align::Center);
    } else {
        let panel = Rect {
            h: rows.iter().map(height).sum(),
            ..body
        };
        ui.quad(
            panel,
            s.control.mix(tint, if s.dark { 0.075 } else { 0.025 }),
            13.,
            1.,
            rule,
        );
        let mut top = panel.y;
        for item in rows {
            let h = height(&item);
            let r = Rect::new(panel.x + 16., top, panel.w - 32., h);
            if top != panel.y {
                ui.fill(Rect { h: 1., ..r }, rule, 0.);
            }
            match item {
                Item::Theme => {
                    let y = r.y + ((r.h - 52.) / 2.).floor();
                    ui.fill(Rect::new(r.x, y + 4., 10., 10.), tint, 5.);
                    ui.label(
                        THEME,
                        Rect::new(r.x + 16., y, r.w - 16., 18.),
                        "Color theme",
                        s.body,
                        s.text,
                        false,
                        Align::Left,
                    );
                    ui.segmented(
                        Rect::new(r.x, y + 22., r.w, 30.),
                        Theme::ALL.map(|t| (t.id(), t.name(), Command::Theme(t))),
                        Some(prefs.theme.id()),
                    );
                }
                Item::Switch(option) => {
                    let hint = if prefs.descriptions { 16. } else { 0. };
                    let y = r.y + ((r.h - 26. - hint) / 2.).floor();
                    ui.system_switch(
                        option.id(),
                        Rect::new(r.x, y, r.w, 26.),
                        option.label(),
                        prefs.enabled(option),
                        Command::Toggle(option),
                    );
                    if prefs.descriptions {
                        ui.ellipsized_label(
                            option.id() + 1,
                            Rect::new(r.x, y + 25., r.w, hint),
                            option.description(),
                            s.caption.max(11.),
                            text,
                            false,
                            Align::Left,
                        );
                    }
                }
            }
            top += h;
        }
    }
    let [summary, clear, reset] = row(footer, 8., [Weight(1.), Fixed(100.), Fixed(122.)]);
    let caption = if count == 1 {
        "1 setting".into()
    } else {
        format!("{count} settings")
    };
    ui.label(
        COUNT,
        summary,
        caption,
        s.caption.max(11.),
        text,
        false,
        Align::Left,
    );
    ui.system_button(
        CLEAR,
        clear,
        Control::button("Clear filters", Command::ClearFilter).enabled(app.filtered()),
        ButtonFace::Push,
    );
    ui.system_button(
        RESET,
        reset,
        Control::button("Reset defaults", Command::Reset).enabled(prefs != Preferences::default()),
        ButtonFace::Push,
    );
    ui.context_item(body, RESET, Some("arrow.counterclockwise"));
}
