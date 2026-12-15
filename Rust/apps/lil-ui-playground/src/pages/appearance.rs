//! Direct comparisons of the symbols, semantic colors and type exposed by lil-ui.
use super::*;

const SYMBOLS: &[Case] = &[
    Case::new(
        "Symbol weights",
        68.,
        r#"use SymbolWeight::*;
let weights = [UltraLight, Thin, Light, Regular,
    Medium, Semibold, Bold, Heavy, Black];
ui.symbol(Symbol::new("folder").weight(weights[i])
    .fallback(Icon::Folder), bounds, s.accent);"#,
    ),
    Case::new(
        "Symbol sizes",
        74.,
        r#"let bounds = Rect::new(x, y, size, size);
let star = Symbol::new("star").fallback(Icon::Star);
ui.symbol(star, bounds, s.text);"#,
    ),
    Case::new(
        "Outline, fill and tint",
        64.,
        r#"let name = if filled { "heart.fill" } else { "heart" };
ui.symbol(Symbol::new(name), bounds, s.red);"#,
    ),
    Case::new(
        "AppKit images",
        84.,
        r#"let image = Decoration::Symbol("folder", accent);
if !ui.decorate(id, bounds, image) {
    ui.icon(Icon::Folder, bounds, tint);
}"#,
    ),
    Case::new(
        "Portable icons",
        60.,
        r#"let icons = [
    Icon::Folder, Icon::File, Icon::Star, Icon::Search,
    Icon::ChevronLeft, Icon::ChevronRight,
];
ui.icon(icons[i], bounds, s.text);"#,
    ),
    Case::new(
        "Missing names and fallback icons",
        76.,
        r#"let glyph = Symbol::new(name.to_owned());
ui.symbol(glyph.clone(), first, s.accent);
ui.symbol(glyph.fallback(Icon::Folder), last,
    s.accent);"#,
    )
    .input(4900),
    Case::new(
        "Clipped symbols",
        64.,
        r#"let clip = Rect { w: bounds.w * fraction, ..bounds };
let star = Symbol::new("star.fill")
    .fallback(Icon::Star);
ui.symbol(star.clone(), bounds, s.separator);
ui.with_clip(clip, |ui| {
    ui.symbol(star, bounds, s.orange);
});"#,
    ),
    Case::new(
        "Non-square bounds",
        76.,
        r#"let r = Rect::new(x, y, 76., 32.);
ui.fill(r, s.text.opacity(0.07), 6.);
ui.symbol(Symbol::new("star"), r, s.accent);"#,
    ),
];

const COLORS: &[Case] = &[
    Case::new(
        "Semantic color inspector",
        168.,
        r#"if let Some(s) = ui.system_style() {
    ui.quad(chip, s.accent, 5., 1., s.separator);
}"#,
    ),
    Case::new(
        "Text and backgrounds",
        60.,
        r#"ui.fill(r, s.window, 8.);
ui.label(id, top, "Window", s.body, s.text,
    true, Align::Center);
ui.text(bottom, "Secondary text", s.caption,
    s.secondary, false, Align::Center);"#,
    ),
    Case::new(
        "Selection and keyboard focus",
        56.,
        r#"let ink = if on { s.selected_text } else { s.text };
let fill = if on { s.selection } else { s.control };
ui.custom(id, r, choice, move |scene, state| {
    let w = if state.input.focused { 2. } else { 0. };
    scene.quad(r, fill, 8., w, s.focus);
});
ui.text(r, label, s.body, ink, false, Align::Center);"#,
    ),
    Case::new(
        "System hues and accent",
        68.,
        r#"let hues = [s.red, s.orange, s.yellow, s.green,
    s.blue, s.purple, s.accent];
ui.fill(bounds, hues[index], radius);"#,
    ),
    Case::new(
        "Opacity over light and dark",
        66.,
        r#"// The factor is clamped to 0 through 1.
let tint = s.blue.opacity(factor);
ui.fill(bounds, tint, 8.);"#,
    ),
    Case::new(
        "Mixing colors",
        96.,
        r#"// Factors outside 0 through 1 use the nearer end.
let color = start.mix(end, factor);
ui.fill(bounds, color, 8.);"#,
    ),
    Case::new(
        "RGB and transparency",
        68.,
        r#"let blue = Color::rgb(0x3366FF);
// Color::rgb ignores the high byte.
let same = Color::rgb(0x803366FF);
let half = blue.opacity(0.5);
let clear = Color::TRANSPARENT;"#,
    ),
];

const TYPOGRAPHY: &[Case] = &[
    Case::new(
        "Text alignment",
        60.,
        r#"let align = [Align::Left, Align::Center,
    Align::Right][index];
ui.label(630, r, "Sample text", 18.,
    s.text, false, align);"#,
    ),
    Case::new(
        "Body and caption sizes",
        62.,
        r#"ui.label(631, body, text, s.body, s.text,
    false, Align::Left);
ui.label(632, caption, text, s.caption, s.secondary,
    false, Align::Left);"#,
    ),
    Case::new(
        "Regular and bold",
        100.,
        r#"ui.label(640, left, text, size, s.text,
    false, Align::Center);
ui.label(641, right, text, size, s.text,
    true, Align::Center);"#,
    ),
    Case::new(
        "Monospaced and proportional text",
        64.,
        r#"ui.label(635, top, text, 16., s.text,
    false, Align::Left);
ui.monospace_label(634, bottom, text, 16.,
    s.text, Align::Left);"#,
    ),
    Case::new(
        "Clipping and ellipsis",
        112.,
        r#"ui.label(636, top, text, s.body, s.text,
    false, Align::Left);
ui.ellipsized_label(633, bottom, text, s.body,
    s.text, false, Align::Left);"#,
    ),
    Case::new(
        "Unicode and emoji",
        86.,
        r#"ui.ellipsized_text(bounds, text, 20., s.text,
    false, Align::Center);"#,
    )
    .input(6900),
    Case::new(
        "Accessible labels and decorative text",
        64.,
        r#"ui.label(637, top, text, s.body, s.text,
    false, Align::Left);
ui.text(bottom, text, s.body, s.text,
    false, Align::Left);"#,
    ),
    Case::new(
        "Hard line breaks",
        58.,
        r#"let text = "First line\nSecond line";
ui.monospace(source, text.escape_debug().to_string(),
    s.body, s.secondary, Align::Left);
ui.ellipsized_label(665, r, text, s.body,
    s.text, false, Align::Left);"#,
    ),
];

pub(super) fn cases(page: Page) -> &'static [Case] {
    match page {
        Page::Symbols => SYMBOLS,
        Page::Colors => COLORS,
        Page::Typography => TYPOGRAPHY,
        _ => unreachable!(),
    }
}

pub(super) fn draw(
    app: &Playground,
    ui: &mut Ui<Command>,
    area: Rect,
    s: SystemStyle,
    index: usize,
) {
    let area = centered(area, 660., area.h);
    match app.page {
        Page::Symbols => symbols(app, ui, area, s, index),
        Page::Colors => colors(app, ui, area, s, index),
        Page::Typography => typography(app, ui, area, s, index),
        _ => unreachable!(),
    }
}

fn segments<const N: usize>(
    app: &Playground,
    ui: &mut Ui<Command>,
    r: Rect,
    id: u32,
    labels: [&str; N],
) -> usize {
    let active = app.get(id);
    let choices =
        std::array::from_fn::<_, N, _>(|i| (id + i as u32, labels[i], Command::Set(id, i)));
    ui.segmented(centered(r, r.w, 30.), choices, Some(id + active as u32));
    active
}

fn caption(ui: &mut Ui<Command>, id: u32, r: Rect, label: impl Into<String>, s: SystemStyle) {
    ui.label(
        id,
        r,
        label,
        s.caption.max(11.),
        s.secondary,
        false,
        Align::Center,
    );
}

fn square(area: Rect, size: f32) -> Rect {
    // Keep the rasterized glyph on pixel boundaries at both backing scales.
    let side = size.min(area.w).min(area.h).floor();
    Rect::new(
        (area.x + (area.w - side) / 2.).round(),
        (area.y + (area.h - side) / 2.).round(),
        side,
        side,
    )
}

// The glyphs and color chips are the choices, with one focus target each.
fn choice(
    ui: &mut Ui<Command>,
    id: u32,
    area: Rect,
    action: Control<Command>,
    selected: bool,
    s: SystemStyle,
) {
    ui.custom(id, area, action, move |scene, state| {
        let fill = if selected {
            s.control.mix(s.accent, if s.dark { 0.25 } else { 0.12 })
        } else {
            s.text.opacity(0.)
        };
        let (border, stroke) = if state.input.focused {
            (2., s.focus)
        } else if selected {
            (1., s.accent)
        } else {
            (0., Color::TRANSPARENT)
        };
        let background = fill.mix(s.text, state.highlight.abs());
        scene.quad(state.rect, background, 8., border, stroke);
    });
}

const WEIGHTS: [(&str, SymbolWeight); 9] = [
    ("Ultra light", SymbolWeight::UltraLight),
    ("Thin", SymbolWeight::Thin),
    ("Light", SymbolWeight::Light),
    ("Regular", SymbolWeight::Regular),
    ("Medium", SymbolWeight::Medium),
    ("Semibold", SymbolWeight::Semibold),
    ("Bold", SymbolWeight::Bold),
    ("Heavy", SymbolWeight::Heavy),
    ("Black", SymbolWeight::Black),
];

const ICONS: [(&str, Icon, &str); 6] = [
    ("folder", Icon::Folder, "Folder"),
    ("doc", Icon::File, "File"),
    ("star", Icon::Star, "Star"),
    ("magnifyingglass", Icon::Search, "Search"),
    ("chevron.left", Icon::ChevronLeft, "Left"),
    ("chevron.right", Icon::ChevronRight, "Right"),
];

fn symbols(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    match index {
        0 => {
            let selected = app.variant(Page::Symbols);
            let (label, weight) = WEIGHTS[selected];
            let [preview, choices] = row(area, 10., [Fixed(80.), Weight(1.)]);
            let [glyph, name] = column(preview, 2., [Weight(1.), Fixed(18.)]);
            ui.symbol(
                Symbol::new("folder").weight(weight).fallback(Icon::Folder),
                square(glyph, 40.),
                s.accent,
            );
            caption(ui, 421, name, label, s);
            let cells = row(centered(choices, choices.w, 42.), 3., [Weight(1.); 9]);
            for (i, (cell, (name, weight))) in cells.into_iter().zip(WEIGHTS).enumerate() {
                let on = i == selected;
                let action = Control::choice(name, on, Command::Select(Page::Symbols, i));
                choice(ui, 400 + i as u32, cell, action, on, s);
                ui.symbol(
                    Symbol::new("textformat").weight(weight),
                    square(cell, 24.),
                    if on { s.accent } else { s.text },
                );
            }
        }
        1 => {
            for (i, (cell, size)) in row(area, 6., [Weight(1.); 6])
                .into_iter()
                .zip([12., 16., 20., 28., 36., 48.])
                .enumerate()
            {
                let [glyph, text] = column(cell, 2., [Weight(1.), Fixed(18.)]);
                ui.symbol(
                    Symbol::new("star").fallback(Icon::Star),
                    square(glyph, size),
                    s.text,
                );
                caption(ui, 430 + i as u32, text, format!("{size} pt"), s);
            }
        }
        2 => {
            let [control, examples] = row(area, 18., [Fixed(162.), Weight(1.)]);
            let filled = segments(app, ui, control, 4100, ["Outline", "Filled"]) == 1;
            let names = [
                ("heart", s.red),
                ("sun.max", s.orange),
                ("leaf", s.green),
                ("folder", s.blue),
                ("moon", s.purple),
            ];
            for (cell, (name, tint)) in row(examples, 4., [Weight(1.); 5]).into_iter().zip(names) {
                let symbol = if filled {
                    Symbol::new(format!("{name}.fill"))
                } else {
                    Symbol::new(name)
                };
                ui.symbol(symbol, square(cell, 31.), tint);
            }
        }
        3 => {
            let [accent, secondary] = column(area, 4., [Weight(1.); 2]);
            for (id, strip, label, colored) in [
                (440, accent, "Accent", true),
                (446, secondary, "Secondary", false),
            ] {
                let [title, icons] = row(strip, 6., [Fixed(86.), Weight(1.)]);
                ui.label(id + 20, title, label, s.body, s.text, false, Align::Left);
                for (i, (cell, (name, icon, _))) in row(icons, 4., [Weight(1.); 6])
                    .into_iter()
                    .zip(ICONS)
                    .enumerate()
                {
                    let r = square(cell, 28.);
                    if !ui.decorate(id + i as u32, r, Decoration::Symbol(name, colored)) {
                        ui.icon(icon, r, if colored { s.accent } else { s.secondary });
                    }
                }
            }
        }
        4 => {
            for (i, (cell, (_, icon, label))) in row(area, 4., [Weight(1.); 6])
                .into_iter()
                .zip(ICONS)
                .enumerate()
            {
                let [glyph, text] = column(cell, 2., [Weight(1.), Fixed(18.)]);
                ui.icon(icon, square(glyph, 30.), s.text);
                caption(ui, 470 + i as u32, text, label, s);
            }
        }
        5 => {
            let [field, first, last] = row(area, 10., [Weight(1.), Fixed(112.), Fixed(112.)]);
            let name = app.input(4900);
            ui.search(
                4900,
                centered(field, field.w, 30.),
                name,
                "Symbol name, e.g. star.fill",
            );
            // Keep the name unchanged so the renderer exercises the same
            // missing-glyph path for empty and unrecognized names.
            for (id, cell, label, fallback) in [
                (4901, first, "No fallback", false),
                (4902, last, "With fallback", true),
            ] {
                let [icon, text] = column(cell, 3., [Weight(1.), Fixed(18.)]);
                let tile = square(icon, 48.);
                ui.fill(tile, s.text.opacity(0.055), 8.);
                let glyph = Symbol::new(name.to_owned());
                let glyph = if fallback {
                    glyph.fallback(Icon::Folder)
                } else {
                    glyph
                };
                ui.symbol(glyph, tile.inset(8.), s.accent);
                caption(ui, id, text, label, s);
            }
        }
        6 => {
            let [control, sample] =
                row(centered(area, 350., area.h), 24., [Weight(1.), Fixed(64.)]);
            let selected = segments(app, ui, control, 4200, ["25%", "50%", "100%"]);
            let bounds = square(sample, 54.);
            let clip = Rect {
                w: bounds.w * [0.25, 0.5, 1.][selected],
                ..bounds
            };
            let star = Symbol::new("star.fill").fallback(Icon::Star);
            ui.symbol(star.clone(), bounds, s.separator);
            ui.with_clip(clip, |ui| ui.symbol(star, bounds, s.orange));
        }
        7 => {
            for (i, (cell, (w, h))) in row(area, 8., [Weight(1.); 3])
                .into_iter()
                .zip([(32., 48.), (48., 48.), (76., 32.)])
                .enumerate()
            {
                let [sample, text] = column(cell, 4., [Weight(1.), Fixed(18.)]);
                let r = centered(sample, w, h);
                ui.fill(r, s.text.opacity(0.07), 6.);
                ui.symbol(Symbol::new("star"), r, s.accent);
                caption(ui, 480 + i as u32, text, format!("{w} × {h} pt"), s);
            }
        }
        _ => unreachable!(),
    }
}

fn inspector(ui: &mut Ui<Command>, area: Rect, s: SystemStyle, selected: usize) {
    let colors = [
        ("Accent", s.accent),
        ("Blue", s.blue),
        ("Purple", s.purple),
        ("Red", s.red),
        ("Orange", s.orange),
        ("Yellow", s.yellow),
        ("Green", s.green),
        ("Focus", s.focus),
        ("Window", s.window),
        ("Content", s.content),
        ("Control", s.control),
        ("Separator", s.separator),
        ("Text", s.text),
        ("Secondary", s.secondary),
        ("Selection", s.selection),
        ("Selected text", s.selected_text),
    ];
    let [detail, grid] = row(area, 12., [Weight(1.), Weight(2.75)]);
    let [preview, title, hex, opacity] =
        column(detail, 2., [Weight(1.), Fixed(25.), Fixed(19.), Fixed(18.)]);
    let (name, color) = colors[selected];
    let sample = square(preview.inset(6.), 132.);
    // Show translucent ink against both light and dark underneath. The value
    // below is the original sRGB color, independent of these backgrounds.
    if color.a < 1. {
        split_background(ui, sample, 18.);
    }
    ui.quad(sample, color, 18., 1., s.separator);
    ui.label(520, title, name, s.body + 2., s.text, true, Align::Center);
    let [r, g, b] = [color.r, color.g, color.b].map(|c| (c * 255.).round() as u8);
    ui.monospace_label(
        521,
        hex,
        format!("#{r:02X}{g:02X}{b:02X}"),
        s.body,
        s.text,
        Align::Center,
    );
    ui.label(
        522,
        opacity,
        format!("{:.0}% opacity", color.a * 100.),
        s.caption.max(11.),
        s.secondary,
        false,
        Align::Center,
    );

    let cells = column(grid, 3., [Weight(1.); 4])
        .into_iter()
        .flat_map(|r| row(r, 3., [Weight(1.); 4]));
    for (i, (cell, (label, color))) in cells.zip(colors).enumerate() {
        let on = selected == i;
        let action = Control::choice(label, on, Command::Select(Page::Colors, i));
        choice(ui, 500 + i as u32, cell, action, on, s);
        let [chip, text] = column(cell.inset(3.), 1., [Weight(1.), Fixed(15.)]);
        // Selection and hover must never tint a translucent sample.
        if color.a < 1. {
            ui.fill(chip, s.control, 5.);
        }
        ui.quad(chip, color, 5., 1., s.separator);
        let text = Rect {
            x: cell.x + 2.,
            w: cell.w - 4.,
            ..text
        };
        ui.ellipsized_text(text, label, s.caption.max(11.), s.text, on, Align::Center);
    }
}

fn colors(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    match index {
        0 => inspector(ui, area, s, app.variant(Page::Colors)),
        1 => {
            let samples = [
                ("Window", s.window),
                ("Content", s.content),
                ("Control", s.control),
            ];
            for (i, (cell, (label, fill))) in row(area, 12., [Weight(1.); 3])
                .into_iter()
                .zip(samples)
                .enumerate()
            {
                ui.quad(cell, fill, 8., 1., s.separator);
                let [top, bottom] = column(cell.inset(8.), 0., [Weight(1.); 2]);
                ui.label(
                    525 + i as u32,
                    top,
                    label,
                    s.body,
                    s.text,
                    true,
                    Align::Center,
                );
                ui.text(
                    bottom,
                    "Secondary text",
                    s.caption,
                    s.secondary,
                    false,
                    Align::Center,
                );
            }
        }
        2 => {
            let cells = row(centered(area, 450., 38.), 8., [Weight(1.); 3]);
            for (i, (r, label)) in cells
                .into_iter()
                .zip(["First", "Second", "Third"])
                .enumerate()
            {
                let on = app.get(530) == i;
                let fill = if on { s.selection } else { s.control };
                let ink = if on { s.selected_text } else { s.text };
                let choice = Control::choice(label, on, Command::Set(530, i));
                ui.custom(530 + i as u32, r, choice, move |scene, state| {
                    let w = if state.input.focused { 2. } else { 0. };
                    scene.quad(r, fill, 8., w, s.focus);
                });
                ui.text(r, label, s.body, ink, false, Align::Center);
            }
        }
        3 => {
            let hues = [
                ("Red", s.red),
                ("Orange", s.orange),
                ("Yellow", s.yellow),
                ("Green", s.green),
                ("Blue", s.blue),
                ("Purple", s.purple),
                ("Accent", s.accent),
            ];
            for (i, (r, (label, color))) in row(area, 4., [Weight(1.); 7])
                .into_iter()
                .zip(hues)
                .enumerate()
            {
                let [sample, text] = column(r, 2., [Weight(1.), Fixed(18.)]);
                ui.fill(square(sample, 38.), color, 19.);
                caption(ui, 550 + i as u32, text, label, s);
            }
        }
        4 | 5 => {
            let (samples, pair) = if index == 5 {
                let [control, samples] = column(area, 8., [Fixed(30.), Weight(1.)]);
                let i = segments(
                    app,
                    ui,
                    centered(control, 302., 30.),
                    5400,
                    ["Blue to purple", "Red to yellow"],
                );
                (samples, Some([(s.blue, s.purple), (s.red, s.yellow)][i]))
            } else {
                (area, None)
            };
            let factors = [-0.25, 0., 0.25, 0.5, 0.75, 1., 1.25];
            for (i, (r, factor)) in row(samples, 8., [Weight(1.); 7])
                .into_iter()
                .zip(factors)
                .enumerate()
            {
                let [sample, text] = column(r, 4., [Weight(1.), Fixed(18.)]);
                if let Some((start, end)) = pair {
                    ui.fill(sample, start.mix(end, factor), 8.);
                } else {
                    split_background(ui, sample, 8.);
                    ui.quad(sample, s.blue.opacity(factor), 8., 1., s.separator);
                }
                let id = if pair.is_some() { 580 } else { 570 };
                caption(ui, id + i as u32, text, format!("{:.0}%", factor * 100.), s);
            }
        }
        6 => {
            let blue = Color::rgb(0x3366ff);
            let samples = [
                ("0x3366FF", blue),
                ("0x803366FF", Color::rgb(0x803366ff)),
                ("50% opacity", blue.opacity(0.5)),
                ("Transparent", Color::TRANSPARENT),
            ];
            for (i, (r, (label, color))) in row(area, 12., [Weight(1.); 4])
                .into_iter()
                .zip(samples)
                .enumerate()
            {
                let [sample, text] = column(r, 5., [Weight(1.), Fixed(18.)]);
                split_background(ui, sample, 8.);
                ui.quad(sample, color, 8., 1., s.separator);
                caption(ui, 590 + i as u32, text, label, s);
            }
        }
        _ => unreachable!(),
    }
}

fn split_background(ui: &mut Ui<Command>, sample: Rect, radius: f32) {
    let sample = sample.inset(1.);
    let radius = radius - 1.;
    let [light, dark] = row(sample, 0., [Weight(1.); 2]);
    ui.with_clip(light, |ui| ui.fill(sample, Color::rgb(0xffffff), radius));
    ui.with_clip(dark, |ui| ui.fill(sample, Color::rgb(0x111111), radius));
}

fn typography(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let line = |ui: &mut Ui<Command>, id, bounds, title: &str| {
        let [label, sample] = row(bounds, 12., [Fixed(112.), Weight(1.)]);
        ui.label(id, label, title, s.body, s.secondary, false, Align::Left);
        sample
    };
    match index {
        0 => {
            let [controls, sample] = row(area, 20., [Fixed(218.), Weight(1.)]);
            let selected = app.variant(Page::Typography);
            ui.segmented(
                centered(controls, controls.w, 30.),
                [
                    (600, "Left", Command::Select(Page::Typography, 0)),
                    (601, "Center", Command::Select(Page::Typography, 1)),
                    (602, "Right", Command::Select(Page::Typography, 2)),
                ],
                Some(600 + selected as u32),
            );
            let align = [Align::Left, Align::Center, Align::Right][selected];
            let r = centered(sample, sample.w, 48.);
            ui.fill(r, s.text.opacity(0.05), 8.);
            ui.label(630, r.inset(10.), "Sample text", 18., s.text, false, align);
        }
        1 => {
            let [body, caption] = column(area, 4., [Weight(1.); 2]);
            for (id, r, label, size, ink) in [
                (631, body, "Body", s.body, s.text),
                (632, caption, "Caption", s.caption, s.secondary),
            ] {
                let sample = line(ui, id - 10, r, label);
                let [sample, scale] = row(sample, 8., [Weight(1.), Fixed(68.)]);
                ui.label(
                    id,
                    sample,
                    "Aa Bb Cc Dd Ee Ff   0123456789",
                    size,
                    ink,
                    false,
                    Align::Left,
                );
                ui.monospace(
                    scale,
                    format!("{size} pt"),
                    s.caption.max(11.),
                    s.secondary,
                    Align::Right,
                );
            }
        }
        2 => {
            let [bar, samples] = column(area, 8., [Fixed(30.), Weight(1.)]);
            let i = segments(
                app,
                ui,
                centered(bar, 254., 30.),
                6100,
                ["13 pt", "20 pt", "28 pt"],
            );
            let size = [13., 20., 28.][i];
            let [left, right] = row(samples, 14., [Weight(1.); 2]);
            for (id, cell, name, bold) in
                [(640, left, "Regular", false), (641, right, "Bold", true)]
            {
                let [sample, label] = column(cell, 2., [Weight(1.), Fixed(18.)]);
                ui.label(id, sample, "Aa Bb 123", size, s.text, bold, Align::Center);
                caption(ui, id + 4, label, name, s);
            }
        }
        3 => {
            let [top, bottom] = column(area, 4., [Weight(1.); 2]);
            let top = line(ui, 642, top, "Proportional");
            let bottom = line(ui, 643, bottom, "Monospaced");
            let text = "iiii  WWWW  1111  8888  0OlI";
            ui.label(635, top, text, 16., s.text, false, Align::Left);
            ui.monospace_label(634, bottom, text, 16., s.text, Align::Left);
        }
        4 => {
            let [bar, top, bottom] = column(area, 8., [Fixed(30.), Weight(1.), Weight(1.)]);
            let i = segments(
                app,
                ui,
                centered(bar, 282., 30.),
                6200,
                ["128 pt", "Full width", "4 pt"],
            );
            let text = "A line of text that extends past the edge";
            for (id, r, title) in [(636, top, "Clip"), (633, bottom, "Ellipsis")] {
                let mut sample = line(ui, id + 20, r, title);
                sample.w = [128., sample.w, 4.][i];
                ui.fill(sample, s.text.opacity(0.07), 3.);
                if id == 633 {
                    ui.ellipsized_label(id, sample, text, s.body, s.text, false, Align::Left);
                } else {
                    ui.label(id, sample, text, s.body, s.text, false, Align::Left);
                }
            }
        }
        5 => {
            let [bar, sample] = column(area, 6., [Fixed(30.), Weight(1.)]);
            let value = app.input(6900);
            ui.search(
                6900,
                centered(bar, 320., 30.),
                value,
                "Enter text to preview",
            );
            let text = if value.is_empty() {
                "Café   Ελληνικά   日本語   العربية   👩🏽‍💻"
            } else {
                value
            };
            ui.ellipsized_text(sample, text, 20., s.text, false, Align::Center);
        }
        6 => {
            let [top, bottom] = column(area, 4., [Weight(1.); 2]);
            let top = line(ui, 660, top, "Label");
            let bottom = line(ui, 661, bottom, "Decoration");
            let text = "Sample text";
            ui.label(637, top, text, s.body, s.text, false, Align::Left);
            ui.text(bottom, text, s.body, s.text, false, Align::Left);
        }
        7 => {
            let [source, result] = row(area, 18., [Weight(1.), Weight(1.)]);
            let text = "First line\nSecond line";
            ui.monospace(
                source,
                text.escape_debug().to_string(),
                s.body,
                s.secondary,
                Align::Left,
            );
            ui.ellipsized_label(665, result, text, s.body, s.text, false, Align::Left);
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{Event, Input, Runtime, Widget, scene};
    use std::time::Duration;

    const NOW: Duration = Duration::ZERO;

    fn example(page: Page) -> Runtime<Playground> {
        let mut app = Playground::default();
        app.open(page);
        let mut rt = Runtime::new(app, crate::MINIMUM.0, crate::MINIMUM.1);
        rt.set_system_style(Some(SystemStyle {
            text: Color::rgb(0x123456),
            accent: Color::rgb(0x007aff),
            red: Color::rgb(0xf00000),
            orange: Color::rgb(0xff8000),
            body: 13.,
            caption: 11.,
            ..SystemStyle::default()
        }));
        rt
    }

    #[test]
    fn weight_changes_the_canvas_glyph_and_keeps_its_portable_fallback() {
        let mut rt = example(Page::Symbols);
        for (i, (_, expected)) in WEIGHTS.into_iter().enumerate() {
            rt.input(NOW, Event::Input(Input::Activate(400 + i as u32)));
            let scene = rt.draw(NOW);
            assert!(scene.commands().iter().any(|cmd| matches!(
                cmd, scene::Command::Symbol { symbol, .. }
                if symbol.name == "folder" && symbol.weight == expected
                    && symbol.fallback == Some(Icon::Folder)
            )));
        }
        let images = |rt: &Runtime<Playground>| {
            rt.system_controls()
                .decorations()
                .iter()
                .filter(|(id, _, kind)| {
                    (440..446).contains(id) && matches!(kind, Decoration::Symbol(_, true))
                })
                .count()
        };
        rt.invoke(NOW, "case", Some("AppKit images")).unwrap();
        assert_eq!(images(&rt), 6);
        rt.command(NOW, "colors").unwrap();
        assert_eq!(images(&rt), 0);
    }

    #[test]
    fn color_inspector_follows_the_window_without_changing_the_selection() {
        let mut rt = example(Page::Colors);
        rt.input(NOW, Event::Input(Input::Activate(515)));
        rt.set_system_style(Some(SystemStyle {
            selected_text: Color::rgb(0x1122ee).opacity(0.5),
            ..SystemStyle::default()
        }));
        assert_eq!(rt.model().variant(Page::Colors), 15);
        for (id, expected) in [
            (520, "Selected text"),
            (521, "#1122EE"),
            (522, "50% opacity"),
        ] {
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.id == id && e.label == expected)
            );
        }
    }

    #[test]
    fn separate_symbol_controls_preserve_their_values_until_reset() {
        let mut rt = example(Page::Symbols);
        rt.invoke(NOW, "case", Some("3")).unwrap();
        rt.input(NOW, Event::Input(Input::Activate(4101)));
        rt.invoke(NOW, "case", Some("7")).unwrap();
        rt.input(NOW, Event::Input(Input::Activate(4201)));
        assert!(rt.draw(NOW).commands().iter().any(|cmd| matches!(
            cmd, scene::Command::Symbol { symbol, slot }
            if symbol.name == "star.fill" && slot.clip.w == slot.bounds.w / 2.
        )));
        rt.invoke(NOW, "case", Some("3")).unwrap();
        assert!(rt.draw(NOW).commands().iter().any(|cmd| matches!(
            cmd, scene::Command::Symbol { symbol, .. } if symbol.name == "heart.fill"
        )));
        rt.command(NOW, "reset").unwrap();
        assert_eq!(rt.model().get(4100), 0);
        assert_eq!(rt.model().get(4200), 0);
    }

    #[test]
    fn alignment_and_fixed_width_labels_use_the_requested_rendering() {
        let mut rt = example(Page::Typography);
        for (i, align) in [Align::Left, Align::Center, Align::Right]
            .into_iter()
            .enumerate()
        {
            let id = 600 + i as u32;
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(600)));
            rt.input(NOW, Event::Input(Input::Activate(id)));
            assert!(rt.draw(NOW).commands().iter().any(|cmd| matches!(
                cmd, scene::Command::Text(t)
                if t.text == "Sample text" && t.align == align
            )));
        }
        rt.invoke(NOW, "case", Some("4")).unwrap();
        let scene = rt.draw(NOW);
        for (id, monospace) in [(634, true), (635, false)] {
            let r = rt.bounds(id).unwrap();
            assert!(scene.commands().iter().any(|cmd| matches!(
                cmd, scene::Command::Text(t) if t.bounds == r && t.monospace == monospace
            )));
        }
    }

    #[test]
    fn narrow_and_clipped_labels_preserve_the_entire_accessible_string() {
        let mut rt = example(Page::Typography);
        rt.invoke(NOW, "case", Some("Clipping and ellipsis"))
            .unwrap();
        let label = rt
            .elements()
            .iter()
            .find(|e| e.id == 633)
            .unwrap()
            .label
            .clone();
        for (id, width) in [(6202, 4.), (6200, 128.)] {
            rt.input(NOW, Event::Input(Input::Activate(id)));
            let scene = rt.draw(NOW);
            for (id, overflow) in [
                (633, scene::TextOverflow::Ellipsis),
                (636, scene::TextOverflow::Clip),
            ] {
                let r = rt.bounds(id).unwrap();
                assert_eq!(r.w, width);
                assert!(rt.elements().iter().any(|e| e.id == id && e.label == label));
                assert!(scene.commands().iter().any(|cmd| matches!(cmd,
                    scene::Command::Text(t) if t.bounds == r && t.overflow == overflow
                )));
            }
        }
    }

    #[test]
    fn custom_symbol_names_and_unicode_samples_stay_out_of_inspection() {
        for (page, id, value) in [
            (Page::Symbols, 4900, "nonexistent.symbol.name"),
            (Page::Typography, 6900, "日本語 🇯🇵 café"),
        ] {
            let mut rt = example(page);
            rt.invoke(NOW, "case", Some("6")).unwrap();
            rt.input(NOW, Event::Input(Input::Activate(id)));
            rt.input(
                NOW,
                Event::Edit {
                    id,
                    text: value.into(),
                },
            );
            assert_eq!(rt.field_value(id), Some(value));
            assert!(!rt.inspect().contains(value));
            let scene = rt.draw(NOW);
            if page == Page::Symbols {
                let fallbacks: Vec<_> = scene
                    .commands()
                    .iter()
                    .filter_map(|cmd| match cmd {
                        scene::Command::Symbol { symbol, .. } if symbol.name == value => {
                            Some(symbol.fallback)
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(fallbacks, [None, Some(Icon::Folder)]);
            } else {
                assert!(scene.commands().iter().any(|cmd| matches!(cmd,
                    scene::Command::Text(t) if t.text == value && t.overflow == scene::TextOverflow::Ellipsis
                )));
            }
            rt.command(NOW, "reset").unwrap();
            assert_eq!(rt.field_value(id), Some(""));
        }
    }
}
