//! Compare symbol styles, inspect the system palette and try text layouts.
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
    )
    .hint("Choose a weight to see how it changes the folder outline."),
    Case::new(
        "Symbol sizes",
        74.,
        r#"let bounds = Rect::new(x, y, size, size);
let star = Symbol::new("star").fallback(Icon::Star);
ui.symbol(star, bounds, s.text);"#,
    )
    .hint("Compare the same star at sizes from 12 to 48 points."),
    Case::new(
        "Outline, fill and tint",
        64.,
        r#"let name = if filled { "heart.fill" } else { "heart" };
ui.symbol(Symbol::new(name), bounds, s.red);"#,
    )
    .hint("Switch to Filled to preview the selected state of each icon."),
    Case::new(
        "AppKit images",
        84.,
        r#"let image = Decoration::Symbol("folder", accent);
if !ui.decorate(id, bounds, image) {
    let ink = if accent { s.accent } else {
        s.secondary
    };
    ui.icon(Icon::Folder, bounds, ink);
}"#,
    )
    .hint("Compare accent and secondary tints on native image views."),
    Case::new(
        "Missing names and fallback icons",
        120.,
        r#"let icons = [
    Icon::Folder, Icon::File, Icon::Star, Icon::Search,
    Icon::ChevronLeft, Icon::ChevronRight,
];
let symbol = Symbol::new(name.to_owned());
ui.symbol(symbol.clone(), first, s.accent);
ui.symbol(symbol.fallback(icons[i]), last, s.accent);"#,
    )
    .hint("Choose a fallback, type star.fill, then clear the name.")
    .input(4900),
];

const COLORS: &[Case] = &[
    Case::new(
        "Semantic color inspector",
        168.,
        r#"let s = ui.system_style().unwrap_or_default();
let colors = [s.accent, s.blue, s.purple, s.red,
    s.orange, s.yellow, s.green, s.focus, s.window,
    s.content, s.control, s.separator, s.text,
    s.secondary, s.selection, s.selected_text];
ui.quad(chip, colors[i], 5., 1., s.separator);"#,
    )
    .hint("Select a swatch to read its hex value and opacity."),
    Case::new(
        "Text and backgrounds",
        56.,
        r#"let fill = [s.window, s.content, s.control][i];
ui.quad(r, fill, 8., 1., s.separator);
ui.label(id, top, title, s.body, s.text,
    true, Align::Center);
ui.text(bottom, "Secondary text", s.caption,
    s.secondary, false, Align::Center);"#,
    )
    .hint("Compare primary and secondary text on three system surfaces."),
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
    )
    .hint("Click First, then press Tab. Only the focus ring moves."),
    Case::new(
        "Opacity over light and dark",
        66.,
        r#"let opacity = [0., 0.25, 0.5, 0.75, 1.][i];
let tint = s.blue.opacity(opacity);
ui.quad(bounds, tint, 8., 1., s.separator);"#,
    )
    .hint("Each swatch puts the same blue over white and black."),
    Case::new(
        "Mixing colors",
        66.,
        r#"let amount = [0., 0.05, 0.1, 0.2, 0.4][i];
let tint = s.control.mix(s.accent, amount);
ui.quad(bounds, tint, 8., 1., s.separator);"#,
    )
    .hint("Compare subtle and strong accent tints for a control background."),
];

const TYPOGRAPHY: &[Case] = &[
    Case::new(
        "Text alignment",
        60.,
        r#"let align = [Align::Left, Align::Center,
    Align::Right][index];
ui.label(630, r, "Project notes", 18.,
    s.text, false, align);"#,
    )
    .hint("Move the title within a fixed width."),
    Case::new(
        "Body and caption sizes",
        62.,
        r#"let text = "Updated yesterday at 4:15 PM";
ui.label(631, body, text, s.body, s.text,
    false, Align::Left);
ui.label(632, caption, text, s.caption, s.secondary,
    false, Align::Left);"#,
    )
    .hint("Compare the system sizes for a main label and a supporting note."),
    Case::new(
        "Regular and bold",
        100.,
        r#"let text = "Chapter 12";
let size = [13., 20., 28.][i];
ui.label(640, left, text, size, s.text,
    false, Align::Center);
ui.label(641, right, text, size, s.text,
    true, Align::Center);"#,
    )
    .hint("Change the point size to see how much space bold text takes."),
    Case::new(
        "Monospaced and proportional text",
        74.,
        r#"let rows = ["Iris  12.50", "Wren  24.75"];
for (i, text) in rows.into_iter().enumerate() {
    ui.label(ids[i], left[i], text, 16., s.text,
        false, Align::Left);
    ui.monospace_label(mono[i], right[i], text,
        16., s.text, Align::Left);
}"#,
    )
    .hint("See how a fixed character width keeps prices aligned."),
    Case::new(
        "Truncating long filenames",
        112.,
        r#"let file = "Golden Gate Bridge at sunset.heic";
ui.label(636, top, file, s.body, s.text,
    false, Align::Left);
ui.ellipsized_label(633, bottom, file, s.body,
    s.text, false, Align::Left);"#,
    )
    .hint("An ellipsis marks a shortened name. Try Full width to reveal it."),
    Case::new(
        "Unicode and emoji",
        86.,
        r#"ui.search(6900, field, input, "Enter text to preview");
let text = if input.is_empty() { demo } else { input };
ui.ellipsized_text(bounds, text, 20., s.text,
    false, Align::Center);"#,
    )
    .hint("Enter text in another script or paste an emoji to preview it.")
    .input(6900),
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
            let [preview, choices] = column(area, 8., [Weight(1.), Fixed(36.)]);
            let [field, first, last] = row(preview, 10., [Weight(1.), Fixed(112.), Fixed(112.)]);
            let name = app.input(4900);
            ui.search(
                4900,
                centered(field, field.w, 30.),
                name,
                "Symbol name, e.g. star.fill",
            );
            let selected = app.get(470);
            let symbol = Symbol::new(name.to_owned());
            for (id, cell, label, glyph) in [
                (4901, first, "No fallback", symbol.clone()),
                (
                    4902,
                    last,
                    "With fallback",
                    symbol.fallback(ICONS[selected].1),
                ),
            ] {
                let [icon, text] = column(cell, 3., [Weight(1.), Fixed(18.)]);
                let tile = square(icon, 48.);
                ui.fill(tile, s.text.opacity(0.055), 8.);
                ui.symbol(glyph, tile.inset(8.), s.accent);
                caption(ui, id, text, label, s);
            }
            let [label, icons] = row(choices, 4., [Fixed(96.), Weight(1.)]);
            ui.label(
                4903,
                label,
                "Fallback icon",
                s.body,
                s.text,
                false,
                Align::Left,
            );
            for (i, (cell, (_, icon, name))) in row(icons, 4., [Weight(1.); 6])
                .into_iter()
                .zip(ICONS)
                .enumerate()
            {
                let on = selected == i;
                let action = Control::choice(name, on, Command::Set(470, i));
                choice(ui, 470 + i as u32, cell, action, on, s);
                ui.icon(icon, square(cell, 22.), if on { s.accent } else { s.text });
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
        3 | 4 => {
            let opacity = index == 3;
            let (base, amounts) = if opacity {
                (570, [0., 0.25, 0.5, 0.75, 1.])
            } else {
                (580, [0., 0.05, 0.1, 0.2, 0.4])
            };
            for (i, (cell, amount)) in row(area, 8., [Weight(1.); 5])
                .into_iter()
                .zip(amounts)
                .enumerate()
            {
                let [sample, text] = column(cell, 4., [Weight(1.), Fixed(18.)]);
                if opacity {
                    split_background(ui, sample, 8.);
                    ui.quad(sample, s.blue.opacity(amount), 8., 1., s.separator);
                } else {
                    ui.quad(sample, s.control.mix(s.accent, amount), 8., 1., s.separator);
                }
                caption(
                    ui,
                    base + i as u32,
                    text,
                    format!("{:.0}%", amount * 100.),
                    s,
                );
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
    ui.with_clip(dark, |ui| ui.fill(sample, Color::rgb(0x000000), radius));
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
            ui.label(
                630,
                r.inset(10.),
                "Project notes",
                18.,
                s.text,
                false,
                align,
            );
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
                    "Updated yesterday at 4:15 PM",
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
                ui.label(id, sample, "Chapter 12", size, s.text, bold, Align::Center);
                caption(ui, id + 4, label, name, s);
            }
        }
        3 => {
            let [left, right] = row(area, 14., [Weight(1.); 2]);
            for (column_id, cell, title) in
                [(642, left, "Proportional"), (643, right, "Monospaced")]
            {
                let [heading, first, second] = column(
                    centered(cell, 144., cell.h),
                    2.,
                    [Fixed(18.), Weight(1.), Weight(1.)],
                );
                ui.label(
                    column_id,
                    heading,
                    title,
                    s.caption.max(11.),
                    s.secondary,
                    false,
                    Align::Left,
                );
                for (i, (r, text)) in [first, second]
                    .into_iter()
                    .zip(["Iris  12.50", "Wren  24.75"])
                    .enumerate()
                {
                    if column_id == 642 {
                        ui.label([635, 646][i], r, text, 16., s.text, false, Align::Left);
                    } else {
                        ui.monospace_label([634, 647][i], r, text, 16., s.text, Align::Left);
                    }
                }
            }
        }
        4 => {
            let [bar, top, bottom] = column(area, 8., [Fixed(30.), Weight(1.), Weight(1.)]);
            let i = segments(
                app,
                ui,
                centered(bar, 282., 30.),
                6200,
                ["128 pt", "192 pt", "Full width"],
            );
            let text = "Golden Gate Bridge at sunset.heic";
            for (id, r, title) in [(636, top, "Default"), (633, bottom, "Ellipsis")] {
                let mut sample = line(ui, id + 20, r, title);
                sample.w = [128., 192., sample.w][i];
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
    fn tab_moves_the_focus_ring_without_changing_the_selected_color() {
        let mut rt = example(Page::Colors);
        rt.invoke(NOW, "case", Some("Selection and keyboard focus"))
            .unwrap();
        rt.input(NOW, Event::Input(Input::Activate(530)));
        assert_eq!(rt.focused(), Some(530));
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(531));
        assert_eq!(rt.model().get(530), 0);
        rt.input(NOW, Event::Input(Input::Space { repeated: false }));
        assert_eq!(rt.model().get(530), 1);
    }

    #[test]
    fn separate_symbol_controls_preserve_their_values_until_reset() {
        let mut rt = example(Page::Symbols);
        rt.invoke(NOW, "case", Some("3")).unwrap();
        rt.input(NOW, Event::Input(Input::Activate(4101)));
        rt.invoke(NOW, "case", Some("Missing names and fallback icons"))
            .unwrap();
        for (i, (_, icon, _)) in ICONS.iter().enumerate() {
            rt.input(NOW, Event::Input(Input::Activate(470 + i as u32)));
            assert!(rt.draw(NOW).commands().iter().any(|cmd| matches!(
                cmd, scene::Command::Symbol { symbol, .. }
                if symbol.name.is_empty() && symbol.fallback == Some(*icon)
            )));
        }
        rt.invoke(NOW, "case", Some("3")).unwrap();
        assert!(rt.draw(NOW).commands().iter().any(|cmd| matches!(
            cmd, scene::Command::Symbol { symbol, .. } if symbol.name == "heart.fill"
        )));
        rt.command(NOW, "reset").unwrap();
        assert_eq!(rt.model().get(4100), 0);
        assert_eq!(rt.model().get(470), 0);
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
                if t.text == "Project notes" && t.align == align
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
    fn truncated_rows_preserve_the_entire_accessible_filename() {
        let mut rt = example(Page::Typography);
        rt.invoke(NOW, "case", Some("Truncating long filenames"))
            .unwrap();
        let label = rt
            .elements()
            .iter()
            .find(|e| e.id == 633)
            .unwrap()
            .label
            .clone();
        assert_eq!(label, "Golden Gate Bridge at sunset.heic");
        rt.input(NOW, Event::Input(Input::Activate(6202)));
        let full = rt.bounds(633).unwrap().w;
        assert!(full > 192.);
        for (id, width) in [(6201, 192.), (6200, 128.), (6202, full)] {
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
    fn tight_bounds_preserve_the_symbol_frame_and_full_accessibility_label() {
        struct NarrowRow;
        impl lil_ui::App for NarrowRow {
            type Action = ();

            fn view(&self, ui: &mut Ui<()>) {
                let bounds = Rect::new(0., 0., 48., 32.);
                ui.with_clip(Rect { w: 24., ..bounds }, |ui| {
                    ui.symbol(Symbol::new("star.fill"), bounds, Color::rgb(0x3366ff));
                });
                let text = Rect::new(48., 0., 4., 32.);
                ui.ellipsized_label(1, text, "Notes.txt", 13., Color::rgb(0), false, Align::Left);
            }

            fn update(&mut self, (): ()) -> Result<(), String> {
                Ok(())
            }
        }
        let mut rt = Runtime::new(NarrowRow, 52., 32.);
        let scene = rt.draw(NOW);
        assert!(scene.commands().iter().any(|cmd| matches!(
            cmd, scene::Command::Symbol { slot, .. }
            if slot.bounds == Rect::new(8., 0., 32., 32.)
                && slot.clip == Rect::new(8., 0., 16., 32.)
        )));
        assert!(scene.commands().iter().any(|cmd| matches!(
            cmd, scene::Command::Text(t)
            if t.bounds.w == 4. && t.overflow == scene::TextOverflow::Ellipsis
        )));
        assert_eq!(rt.elements()[0].label, "Notes.txt");
    }

    #[test]
    fn custom_symbol_names_and_unicode_samples_stay_out_of_inspection() {
        for (page, title, id, value) in [
            (
                Page::Symbols,
                "Missing names and fallback icons",
                4900,
                "nonexistent.symbol.name",
            ),
            (
                Page::Typography,
                "Unicode and emoji",
                6900,
                "日本語 🇯🇵 café",
            ),
        ] {
            let mut rt = example(page);
            rt.invoke(NOW, "case", Some(title)).unwrap();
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
