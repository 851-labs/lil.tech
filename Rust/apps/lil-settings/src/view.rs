mod macos;

use crate::model::{Command, Item, Preferences, Settings, Switch, Theme};
use lil_ui::layout::{Track::*, column, row};
use lil_ui::{Align, ButtonStyle, Color, Rect, Ui};

// IDs are attached to settings, independent of the position of a search result.
pub const SEARCH: u32 = 1;
pub const RESET: u32 = 2;
pub const CLEAR: u32 = 3;
pub const CHANGED: u32 = 4;
const HEADING: u32 = 5;
const COUNT: u32 = 6;
const EMPTY: u32 = 7;
const THEME: u32 = 10;

impl Switch {
    pub fn id(self) -> u32 {
        20 + self as u32 * 2 // reserve the next ID for the description
    }
}

impl Theme {
    pub fn id(self) -> u32 {
        THEME + 1 + self as u32
    }

    fn accent(self) -> Color {
        Color::rgb(match self {
            Self::Ocean => 0x8fbaff,
            Self::Pine => 0x6cdcbc,
            Self::Plum => 0xefa7df,
        })
    }
}

struct Palette {
    window: Color,
    card: Color,
    line: Color,
    muted: Color,
    control: ButtonStyle,
}

impl Palette {
    fn new(prefs: Preferences) -> Self {
        let window = Color::rgb(match prefs.theme {
            Theme::Ocean => 0x101825,
            Theme::Pine => 0x0e1d1b,
            Theme::Plum => 0x201422,
        });
        let accent = prefs.theme.accent();
        let white = Color::rgb(0xffffff);
        let mix = |low, high| window.mix(white, if prefs.contrast { high } else { low });
        Self {
            window,
            card: window.mix(accent, 0.08),
            line: mix(0.16, 0.50),
            muted: mix(0.65, 0.91),
            control: ButtonStyle {
                fill: window.mix(accent, 0.17),
                text: mix(0.94, 1.),
                focus: accent,
                radius: 8.,
                size: 13.,
                bold: true,
            },
        }
    }
}

pub fn draw(app: &Settings, ui: &mut Ui<Command>) {
    if let Some(style) = ui.system_style() {
        return macos::draw(app, ui, style);
    }
    let colors = Palette::new(app.prefs);
    let style = colors.control;
    let window = ui.bounds();
    ui.fill(window, colors.window, 0.);
    let side = (window.w * 0.05).clamp(18., 28.);
    let width = (window.w - 2. * side).min(600.);
    let body = Rect::new((window.w - width) * 0.5, 32., width, window.h - 50.);
    let [heading, search, summary, results] =
        column(body, 8., [Fixed(38.), Fixed(36.), Fixed(32.), Weight(1.)]);
    let [title, reset] = row(heading, 8., [Weight(1.), Fixed(116.)]);
    ui.label(
        HEADING,
        title,
        "Settings",
        26.,
        style.text,
        true,
        Align::Left,
    );
    ui.button_enabled(
        RESET,
        Rect {
            y: reset.y + 3.,
            h: reset.h - 6.,
            ..reset
        },
        "Reset defaults",
        Command::Reset,
        style,
        app.prefs != Preferences::default(),
    );

    let [field, clear] = row(search, 8., [Weight(1.), Fixed(116.)]);
    let field_style = ButtonStyle {
        fill: colors.card,
        size: 14.,
        bold: false,
        ..style
    };
    ui.field_styled(SEARCH, field, &app.search, "Search settings", field_style);
    ui.button_enabled(
        CLEAR,
        clear,
        "Clear filters",
        Command::ClearFilter,
        style,
        app.filtered(),
    );

    let items = app.visible();
    let [count, changed] = row(summary, 8., [Weight(1.), Fixed(154.)]);
    let count_text = match items.len() {
        1 => "1 setting".into(),
        n => format!("{n} settings"),
    };
    ui.label(
        COUNT,
        count,
        count_text,
        13.,
        colors.muted,
        false,
        Align::Left,
    );
    ui.toggle(
        CHANGED,
        changed.translated(-8., 0.),
        "Changed only",
        app.changed_only,
        Command::ChangedOnly,
        ButtonStyle {
            fill: colors.window,
            bold: false,
            ..style
        },
    );

    if items.is_empty() {
        let info = if app.changed_only && app.search.is_empty() {
            "All settings use their defaults."
        } else {
            "No settings match these filters."
        };
        let [empty] = column(results, 0., [Fixed(84.)]);
        ui.quad(empty, colors.card, 12., 1., colors.line);
        ui.label(EMPTY, empty, info, 15., style.text, false, Align::Center);
        return;
    }

    // Base row heights on the full list. Narrowing a search only moves rows up.
    let prefs = app.prefs;
    let compact = if prefs.compact { 6. } else { 0. };
    let theme_h = 80. - compact;
    let hint_h = if prefs.descriptions { 18. } else { 0. };
    let switch_h = ((results.h - 80.) / 4.).floor().min(74.) - compact - 18. + hint_h;
    let height = |item: &Item| {
        if *item == Item::Theme {
            theme_h
        } else {
            switch_h
        }
    };
    let panel = Rect {
        h: items.iter().map(height).sum(),
        ..results
    };
    ui.quad(panel, colors.card, 12., 1., colors.line);
    let mut y = panel.y;
    for item in items {
        let bounds = Rect {
            y,
            h: height(&item),
            ..panel
        };
        if y > panel.y {
            ui.fill(
                Rect::new(panel.x + 16., y, panel.w - 32., 1.),
                colors.line,
                0.,
            );
        }
        match item {
            Item::Theme => theme_choices(ui, prefs.theme, bounds, &colors),
            Item::Switch(s) => {
                let row = bounds.inset(4.);
                let h = if prefs.descriptions {
                    (row.h - hint_h).min(34.)
                } else {
                    row.h
                };
                let control = Rect {
                    y: row.y + ((row.h - h - hint_h) * 0.5).floor(),
                    h,
                    ..row
                };
                ui.toggle(
                    s.id(),
                    control,
                    s.label(),
                    prefs.enabled(s),
                    Command::Toggle(s),
                    ButtonStyle {
                        fill: colors.card,
                        size: 15.,
                        ..style
                    },
                );
                if prefs.descriptions {
                    let label = Rect::new(row.x + 12., control.bottom(), row.w - 24., hint_h);
                    ui.label(
                        s.id() + 1,
                        label,
                        s.description(),
                        13.,
                        colors.muted,
                        false,
                        Align::Left,
                    );
                }
            }
        }
        y = bounds.bottom();
    }
}

fn theme_choices(ui: &mut Ui<Command>, current: Theme, bounds: Rect, colors: &Palette) {
    let style = colors.control;
    let column_box = Rect::new(
        bounds.x + 16.,
        bounds.y + 8.,
        bounds.w - 32.,
        bounds.h - 20.,
    );
    let [title, buttons] = column(column_box, 4., [Weight(1.), Fixed(32.)]);
    ui.label(
        THEME,
        title,
        Item::Theme.label(),
        15.,
        style.text,
        true,
        Align::Left,
    );
    for (choice, cell) in Theme::ALL
        .into_iter()
        .zip(row(buttons, 6., [Weight(1.); 3]))
    {
        ui.choice(
            choice.id(),
            cell,
            choice.name(),
            choice == current,
            Command::Theme(choice),
            ButtonStyle {
                fill: colors.card.mix(choice.accent(), 0.12),
                text: choice.accent(),
                focus: style.text,
                ..style
            },
        );
    }
}
