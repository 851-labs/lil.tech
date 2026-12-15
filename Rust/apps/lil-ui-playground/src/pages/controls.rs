//! Live AppKit specimens. Every example has a distinct control ID and state.
use super::*;

pub(super) fn cases(page: Page) -> &'static [Case] {
    match page {
        Page::Buttons => BUTTONS,
        Page::Switches => SWITCHES,
        Page::Segments => SEGMENTS,
        Page::Glass => GLASS,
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
    match app.page {
        Page::Buttons => buttons(app, ui, area, s, index),
        Page::Switches => switches(app, ui, area, s, index),
        Page::Segments => segments(app, ui, area, s, index),
        Page::Glass => glass(app, ui, area, s, index),
        _ => unreachable!(),
    }
}

const BUTTONS: &[Case] = &[
    Case::new(
        "Push button",
        56.,
        r#"let done = app.checked(Page::Buttons, 0);
let label = if done { "Activated" } else { "Button" };
let press = Command::Toggle(Page::Buttons, 0);
let button = Control::button(label, press);
ui.system_button(100, r, button, ButtonFace::Push);"#,
    ),
    Case::new(
        "Prominent button",
        56.,
        r#"let on = app.checked(Page::Buttons, 1);
let text = if on { "Activated" } else { "Prominent" };
let press = Command::Toggle(Page::Buttons, 1);
ui.system_button(101, r, Control::button(text, press),
    ButtonFace::Prominent);"#,
    ),
    Case::new(
        "Symbol and tooltip",
        64.,
        r#"let on = app.get(102) != 0;
let name = if on { "star.fill" } else { "star" };
let tip = if on { "Unfavorite" } else { "Favorite" };
let press = Command::Set(102, usize::from(!on));
ui.system_button(102, r, Control::button(tip, press),
    ButtonFace::Symbol(name));"#,
    ),
    Case::new(
        "Disabled buttons",
        62.,
        r#"let button = Control::button("Disabled", action)
    .enabled(false);
ui.system_button(103, r, button, ButtonFace::Push);"#,
    ),
    Case::new(
        "Flexible tints",
        86.,
        r#"let tints = [Tint::Standard, Tint::Gray,
    Tint::Orange, Tint::Accent];
for (i, tint) in tints.into_iter().enumerate() {
    let id = 104 + i as u32;
    let face = ButtonFace::Flexible(18., tint);
    ui.system_button(id, r[i], digits(app, id), face);
}"#,
    ),
    Case::new(
        "Flexible sizes",
        92.,
        r#"let keys = [(108, small, 13.), (109, medium, 17.),
    (110, large, 22.)];
for (id, slot, size) in keys {
    let face = ButtonFace::Flexible(size, Tint::Gray);
    ui.system_button(id, slot, digits(app, id), face);
}"#,
    ),
    Case::new(
        "Keyboard focus",
        78.,
        r#"for (i, r) in slots.into_iter().enumerate() {
    let id = 111 + i as u32;
    let b = button(app, id, labels[i]).enabled(i != 1);
    ui.system_button(id, r, b, ButtonFace::Push);
}"#,
    ),
    Case::new(
        "Long label",
        60.,
        r#"let title = "A button with a longer label";
let button = Control::button(title, press);
ui.system_button(114, r, button, ButtonFace::Push);"#,
    ),
    Case::new(
        "Clipped button",
        70.,
        r#"// A partial clip keeps the button on the canvas.
let clip = Rect { w: r.w - 14., ..r };
ui.with_clip(clip, |ui| {
    ui.system_button(116, r, button, ButtonFace::Push);
});"#,
    ),
];

const SWITCHES: &[Case] = &[
    Case::new(
        "Off by default",
        56.,
        r#"let on = app.checked(Page::Switches, 0);
let flip = Command::Toggle(Page::Switches, 0);
ui.system_switch(120, r, "Switch", on, flip);"#,
    ),
    Case::new(
        "On by default",
        56.,
        r#"let on = !app.checked(Page::Switches, 1);
let flip = Command::Toggle(Page::Switches, 1);
ui.system_switch(121, r, "Switch", on, flip);"#,
    ),
    Case::new(
        "Clickable label",
        56.,
        r#"let on = app.checked(Page::Switches, 2);
let flip = Command::Toggle(Page::Switches, 2);
ui.system_switch(122, row, "Click this label",
    on, flip);"#,
    ),
    Case::new(
        "Long label",
        60.,
        r#"let label = "A switch with a longer label";
let on = app.get(123) == 1;
let flip = Command::Set(123, usize::from(!on));
ui.system_switch(123, narrow, label, on, flip);"#,
    ),
    Case::new(
        "Keyboard focus",
        78.,
        r#"for (id, r, name) in [(125, first, "First"),
    (126, second, "Second")] {
    let on = app.get(id) == 1;
    ui.system_switch(id, r, name, on, flip(app, id));
}"#,
    ),
    Case::new(
        "Clipped switch",
        60.,
        r#"let clip = Rect { w: r.w - 6., ..r };
ui.with_clip(clip, |ui| {
    ui.system_switch(127, r, "Switch", on, flip);
});"#,
    ),
    Case::new(
        "Disabled off",
        56.,
        r#"let off = Control::toggle("Switch", false, flip)
    .enabled(false);
ui.system_switch_control(128, r, off);"#,
    ),
    Case::new(
        "Disabled on",
        56.,
        r#"let on = Control::toggle("Switch", true, flip)
    .enabled(false);
ui.system_switch_control(129, r, on);"#,
    ),
];

const SEGMENTS: &[Case] = &[
    Case::new(
        "Single selection",
        56.,
        r#"let pick = |i| Command::Select(Page::Segments, i);
let id = 140 + app.variant(Page::Segments) as u32;
ui.segmented(r, [(140, "One", pick(0)),
    (141, "Two", pick(1)), (142, "Three", pick(2))],
    Some(id));"#,
    ),
    Case::new(
        "No selection",
        56.,
        r#"let id = app.get(143) as u32;
let set = |n| Command::Set(143, n);
ui.segmented(r, [(143, "One", set(143)),
    (144, "Two", set(144)), (145, "Three", set(145))],
    (id != 0).then_some(id));"#,
    ),
    Case::new(
        "Two segments",
        56.,
        r#"let id = 147 + app.get(147) as u32;
ui.segmented(r, [
    (147, "First", Command::Set(147, 0)),
    (148, "Second", Command::Set(147, 1)),
], Some(id));"#,
    ),
    Case::new(
        "Five segments",
        56.,
        r#"let items = ["1", "2", "3", "4", "5"];
let choices = std::array::from_fn::<_, 5, _>(|i| {
    (149 + i as u32, items[i], Command::Set(149, i))
});
let id = 149 + app.get(149) as u32;
ui.segmented(r, choices, Some(id));"#,
    ),
    Case::new(
        "Keyboard navigation",
        78.,
        r#"// Tab visits the group once. Arrows select a segment.
let pick = |i| Command::Set(154, i);
let id = 154 + app.get(154) as u32;
ui.segmented(r, [(154, "Left", pick(0)),
    (155, "Center", pick(1)), (156, "Right", pick(2))],
    Some(id));"#,
    ),
    Case::new(
        "Equal widths",
        56.,
        r#"let pick = |i| Command::Set(157, i);
let id = 157 + app.get(157) as u32;
ui.segmented(r, [(157, "Short", pick(0)),
    (158, "A longer label", pick(1)),
    (159, "Last", pick(2))], Some(id));"#,
    ),
    Case::new(
        "Clipped group",
        60.,
        r#"let clip = Rect { w: r.w - 12., ..r };
ui.with_clip(clip, |ui| {
    ui.segmented(r, choices, Some(selected));
});"#,
    ),
    Case::new(
        "Disabled first segment",
        56.,
        r#"let n = app.get(1070).checked_sub(1).unwrap_or(1);
let labels = ["One", "Two", "Three"];
ui.segmented_controls(r, [0, 1, 2].map(|i| {
    let pick = Command::Set(1070, i + 1);
    let c = Control::choice(labels[i], i == n, pick);
    (1070 + i as u32, c.enabled(i != 0))
}));"#,
    ),
    Case::new(
        "Disabled middle segment",
        56.,
        r#"let n = app.get(1073).checked_sub(1).unwrap_or(0);
let labels = ["One", "Two", "Three"];
ui.segmented_controls(r, [0, 1, 2].map(|i| {
    let pick = Command::Set(1073, i + 1);
    let c = Control::choice(labels[i], i == n, pick);
    (1073 + i as u32, c.enabled(i != 1))
}));"#,
    ),
    Case::new(
        "Disabled selected segment",
        78.,
        r#"let n = app.get(1076).checked_sub(1).unwrap_or(1);
let labels = ["One", "Two", "Three"];
ui.segmented_controls(r, [0, 1, 2].map(|i| {
    let pick = Command::Set(1076, i + 1);
    let c = Control::choice(labels[i], i == n, pick);
    (1076 + i as u32, c.enabled(i != 1))
}));"#,
    ),
    Case::new(
        "All segments disabled",
        56.,
        r#"let n = app.get(1079).checked_sub(1).unwrap_or(1);
let labels = ["One", "Two", "Three"];
ui.segmented_controls(r, [0, 1, 2].map(|i| {
    let pick = Command::Set(1079, i + 1);
    let c = Control::choice(labels[i], i == n, pick);
    (1079 + i as u32, c.enabled(false))
}));"#,
    ),
];

const GLASS: &[Case] = &[
    Case::new(
        "Glass background",
        78.,
        r#"if !ui.decorate(183, bar, Decoration::Glass) {
    let solid = Color { a: 1., ..s.control };
    ui.quad(bar, solid, 22., 1., s.separator);
}
ui.segmented(group, choices, Some(selected));"#,
    ),
    Case::new(
        "Symbol buttons",
        78.,
        r#"ui.decorate(184, bar, Decoration::Glass);
let button = Control::button("Favorite", press);
ui.system_button(185, slot, button,
    ButtonFace::Symbol("star"));"#,
    ),
    Case::new(
        "Opaque fallback",
        110.,
        r#"let glass = app.get(188) == 1
    && ui.decorate(189, bar, Decoration::Glass);
if !glass {
    let solid = Color { a: 1., ..s.control };
    ui.quad(bar, solid, 22., 1., s.separator);
}"#,
    ),
    Case::new(
        "Clipped material",
        82.,
        r#"ui.with_clip(clip, |ui| {
    if !ui.decorate(191, bar, Decoration::Glass) {
        let solid = Color { a: 1., ..s.control };
        ui.quad(bar, solid, 22., 1., s.separator);
    }
});"#,
    ),
];

fn flip(app: &Playground, id: u32) -> Command {
    Command::Set(id, usize::from(app.get(id) == 0))
}

fn button(app: &Playground, id: u32, title: &str) -> Control<Command> {
    let label = if app.get(id) != 0 { "Activated" } else { title };
    Control::button(label, flip(app, id))
}

fn digits(app: &Playground, id: u32) -> Control<Command> {
    let label = if app.get(id) == 0 { "123" } else { "456" };
    Control::button(label, flip(app, id))
}

fn hint(ui: &mut Ui<Command>, id: u32, r: Rect, text: &str, s: SystemStyle) {
    ui.label(
        id,
        r,
        text,
        s.caption.max(11.),
        s.secondary,
        false,
        Align::Center,
    );
}

// Mark the cut edge even when the canvas control and card have the same fill.
fn highlight_clip(ui: &mut Ui<Command>, r: Rect, clip: Rect, s: SystemStyle) {
    let back = r.inset(-8.);
    ui.fill(back, s.control.mix(s.text, 0.1), 12.);
    let edge = Rect::new(clip.right(), back.y, 1., back.h);
    ui.fill(edge, s.secondary, 0.);
}

fn buttons(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    use ButtonFace::*;
    match index {
        0 | 1 => {
            let (name, face) = if index == 0 {
                ("Button", Push)
            } else {
                ("Prominent", Prominent)
            };
            let label = if app.checked(Page::Buttons, index) {
                "Activated"
            } else {
                name
            };
            let press = Command::Toggle(Page::Buttons, index);
            ui.system_button(
                100 + index as u32,
                centered(area, 132., 34.),
                Control::button(label, press),
                face,
            );
        }
        2 => {
            let on = app.get(102) != 0;
            let (tip, name) = if on {
                ("Unfavorite", "star.fill")
            } else {
                ("Favorite", "star")
            };
            ui.system_button(
                102,
                centered(area, 44., 36.),
                Control::button(tip, flip(app, 102)),
                Symbol(name),
            );
        }
        3 => {
            let slots = row(
                centered(area, 416., 36.),
                12.,
                [Fixed(110.), Fixed(110.), Fixed(48.), Weight(1.)],
            );
            for ((id, label, face), slot) in [
                (103, "Disabled", Push),
                (1000, "Prominent", Prominent),
                (1001, "Favorite", Symbol("star")),
                (1002, "Flexible", Flexible(15., Tint::Accent)),
            ]
            .into_iter()
            .zip(slots)
            {
                ui.system_button(
                    id,
                    slot,
                    Control::button(label, flip(app, id)).enabled(false),
                    face,
                );
            }
        }
        4 => {
            let slots = row(centered(area, 438., 76.), 10., [Weight(1.); 4]);
            for (i, (name, tint)) in [
                ("Standard", Tint::Standard),
                ("Gray", Tint::Gray),
                ("Orange", Tint::Orange),
                ("Accent", Tint::Accent),
            ]
            .into_iter()
            .enumerate()
            {
                let id = 104 + i as u32;
                let [key, caption] = column(slots[i], 6., [Weight(1.), Fixed(18.)]);
                ui.system_button(id, key, digits(app, id), Flexible(18., tint));
                hint(ui, 1010 + i as u32, caption, name, s);
            }
        }
        5 => {
            let slots = row(centered(area, 398., 88.), 10., [Weight(1.); 3]);
            for (i, (size, height)) in [(13., 30.), (17., 44.), (22., 60.)].into_iter().enumerate()
            {
                let id = 108 + i as u32;
                let [top, caption] = column(slots[i], 5., [Weight(1.), Fixed(18.)]);
                let key = centered(top, height + 50., height);
                ui.system_button(id, key, digits(app, id), Flexible(size, Tint::Gray));
                hint(ui, 1020 + i as u32, caption, &format!("{size} pt"), s);
            }
        }
        6 => {
            let [group, caption] = column(centered(area, 404., 62.), 8., [Fixed(34.), Weight(1.)]);
            let slots = row(group, 10., [Weight(1.); 3]);
            for (i, title) in ["First", "Disabled", "Last"].into_iter().enumerate() {
                let id = 111 + i as u32;
                ui.system_button(id, slots[i], button(app, id, title).enabled(i != 1), Push);
            }
            hint(
                ui,
                1030,
                caption,
                "Tab skips disabled buttons. Press Space or Return to activate.",
                s,
            );
        }
        7 => {
            let [narrow, wide] = row(centered(area, 414., 34.), 18., [Fixed(130.), Weight(1.)]);
            for (id, r) in [(114, narrow), (115, wide)] {
                ui.system_button(id, r, button(app, id, "A button with a longer label"), Push);
            }
        }
        8 => {
            let r = centered(area, 180., 36.);
            let clip = Rect { w: r.w - 14., ..r };
            highlight_clip(ui, r, clip, s);
            ui.with_clip(clip, |ui| {
                ui.system_button(116, r, button(app, 116, "Button"), Push)
            });
        }
        _ => unreachable!(),
    }
}

fn switches(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let show = |ui: &mut Ui<Command>, id, r, label| {
        ui.system_switch(id, r, label, app.get(id) != 0, flip(app, id));
    };
    match index {
        0..=2 => {
            let (label, width) = if index == 2 {
                ("Click this label", 340.)
            } else {
                ("Switch", 194.)
            };
            let on = app.checked(Page::Switches, index) ^ (index == 1);
            ui.system_switch(
                120 + index as u32,
                centered(area, width, 34.),
                label,
                on,
                Command::Toggle(Page::Switches, index),
            );
        }
        3 => {
            let [narrow, wide] = row(centered(area, 458., 34.), 24., [Fixed(162.), Weight(1.)]);
            let label = "A switch with a longer label";
            show(ui, 123, narrow, label);
            show(ui, 124, wide, label);
        }
        4 => {
            let [group, caption] = column(centered(area, 372., 62.), 8., [Fixed(34.), Weight(1.)]);
            let [first, second] = row(group, 44., [Weight(1.); 2]);
            show(ui, 125, first, "First");
            show(ui, 126, second, "Second");
            hint(
                ui,
                1040,
                caption,
                "Press Tab to move focus and Space to toggle.",
                s,
            );
        }
        5 => {
            let r = centered(area, 214., 36.);
            let clip = Rect { w: r.w - 6., ..r };
            highlight_clip(ui, r, clip, s);
            ui.with_clip(clip, |ui| show(ui, 127, r, "Switch"));
        }
        6 | 7 => {
            let id = if index == 6 { 128 } else { 129 };
            let switch = Control::toggle("Switch", index == 7, flip(app, id)).enabled(false);
            ui.system_switch_control(id, centered(area, 194., 34.), switch);
        }
        _ => unreachable!(),
    }
}

fn group<const N: usize>(
    app: &Playground,
    ui: &mut Ui<Command>,
    r: Rect,
    id: u32,
    labels: [&str; N],
) {
    let choices =
        std::array::from_fn::<_, N, _>(|i| (id + i as u32, labels[i], Command::Set(id, i)));
    ui.segmented(r, choices, Some(id + app.get(id) as u32));
}

fn segments(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let r = centered(area, 326., 34.);
    match index {
        0 => {
            let pick = |i| Command::Select(Page::Segments, i);
            let selected = 140 + app.variant(Page::Segments) as u32;
            ui.segmented(
                r,
                [
                    (140, "One", pick(0)),
                    (141, "Two", pick(1)),
                    (142, "Three", pick(2)),
                ],
                Some(selected),
            );
        }
        1 => {
            let [options, clear] = row(centered(area, 414., 34.), 12., [Weight(1.), Fixed(94.)]);
            let id = app.get(143) as u32;
            let set = |n| Command::Set(143, n);
            ui.segmented(
                options,
                [
                    (143, "One", set(143)),
                    (144, "Two", set(144)),
                    (145, "Three", set(145)),
                ],
                (id != 0).then_some(id),
            );
            ui.system_button(
                146,
                clear,
                Control::button("Clear", set(0)).enabled(id != 0),
                ButtonFace::Push,
            );
        }
        2 => group(app, ui, centered(area, 232., 34.), 147, ["First", "Second"]),
        3 => group(app, ui, r, 149, ["1", "2", "3", "4", "5"]),
        4 => {
            let [options, caption] =
                column(centered(area, 398., 62.), 8., [Fixed(34.), Weight(1.)]);
            group(app, ui, options, 154, ["Left", "Center", "Right"]);
            hint(
                ui,
                1050,
                caption,
                "Tab focuses the group. Use ← and → to change the selection.",
                s,
            );
        }
        5 => group(
            app,
            ui,
            centered(area, 420., 34.),
            157,
            ["Short", "A longer label", "Last"],
        ),
        6 => {
            let clip = Rect { w: r.w - 12., ..r };
            highlight_clip(ui, r, clip, s);
            ui.with_clip(clip, |ui| group(app, ui, r, 1060, ["One", "Two", "Three"]));
        }
        7..=10 => {
            let (id, initial, enabled) = match index {
                7 => (1070, 1, [false, true, true]),
                8 => (1073, 0, [true, false, true]),
                9 => (1076, 1, [true, false, true]),
                _ => (1079, 1, [false; 3]),
            };
            let r = if index == 9 {
                let [group, caption] =
                    column(centered(area, 398., 62.), 8., [Fixed(34.), Weight(1.)]);
                hint(
                    ui,
                    1082,
                    caption,
                    "Choose One or Three. Reset page restores Two.",
                    s,
                );
                centered(group, 326., 34.)
            } else {
                r
            };
            // Zero means the user has not yet changed the initial selection.
            let n = app.get(id).checked_sub(1).unwrap_or(initial);
            let labels = ["One", "Two", "Three"];
            ui.segmented_controls(
                r,
                [0, 1, 2].map(|i| {
                    let pick = Command::Set(id, i + 1);
                    let c = Control::choice(labels[i], i == n, pick);
                    (id + i as u32, c.enabled(enabled[i]))
                }),
            );
        }
        _ => unreachable!(),
    }
}

fn material(ui: &mut Ui<Command>, id: u32, bar: Rect, s: SystemStyle, requested: bool) {
    if !requested || !ui.decorate(id, bar, Decoration::Glass) {
        let solid = Color { a: 1., ..s.control };
        ui.quad(bar, solid, 22., 1., s.separator);
    }
}

fn glass(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let [panel, toggle] = if index == 2 {
        column(area, 6., [Weight(1.), Fixed(32.)])
    } else {
        [area, Rect::default()]
    };
    // Use flat swatches so the material and its solid fallback are easy to compare.
    let sample = centered(panel, 430., panel.h);
    for (r, color) in row(sample, 0., [Weight(1.); 4])
        .into_iter()
        .zip([s.blue, s.purple, s.red, s.orange])
    {
        ui.with_clip(r, |ui| ui.fill(sample, s.control.mix(color, 0.54), 10.));
    }
    let bar = centered(panel, if index == 0 { 304. } else { 222. }, 52.);
    match index {
        0 => {
            material(ui, 183, bar, s, true);
            let pick = |i| Command::Select(Page::Glass, i);
            let selected = 180 + app.variant(Page::Glass) as u32;
            ui.segmented(
                bar.inset(9.),
                [
                    (180, "One", pick(0)),
                    (181, "Two", pick(1)),
                    (182, "Three", pick(2)),
                ],
                Some(selected),
            );
        }
        1 => {
            material(ui, 184, bar, s, true);
            let slots = row(bar.inset(8.), 8., [Weight(1.); 3]);
            for (i, (off, on)) in [
                (("Favorite", "star"), ("Unfavorite", "star.fill")),
                (("Like", "heart"), ("Unlike", "heart.fill")),
                (
                    ("Bookmark", "bookmark"),
                    ("Remove bookmark", "bookmark.fill"),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let id = 185 + i as u32;
                let (title, name) = if app.get(id) == 0 { off } else { on };
                ui.system_button(
                    id,
                    slots[i],
                    Control::button(title, flip(app, id)),
                    ButtonFace::Symbol(name),
                );
            }
        }
        2 => {
            let request = app.get(188) == 1;
            material(ui, 189, bar, s, request);
            ui.system_button(
                190,
                bar.inset(9.),
                button(app, 190, "Button"),
                ButtonFace::Push,
            );
            ui.system_switch(
                188,
                centered(toggle, 222., 32.),
                "Request glass",
                request,
                flip(app, 188),
            );
        }
        3 => {
            let clip = Rect {
                w: bar.w - 12.,
                ..bar
            };
            ui.with_clip(clip, |ui| {
                material(ui, 191, bar, s, true);
                ui.system_button(
                    192,
                    centered(bar, 154., 34.),
                    button(app, 192, "Button"),
                    ButtonFace::Push,
                );
            });
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{DrawOptions, Element, Event, Input, Role, Runtime, Widget, scene};
    use std::time::Duration;

    const NOW: Duration = Duration::ZERO;

    fn page(page: Page) -> Runtime<Playground> {
        let mut rt = Runtime::new(Playground::default(), crate::MINIMUM.0, crate::MINIMUM.1);
        rt.set_system_style(Some(SystemStyle {
            body: 13.,
            ..Default::default()
        }));
        rt.command(NOW, page.action().id).unwrap();
        rt
    }

    fn show(rt: &mut Runtime<Playground>, name: &str) {
        rt.invoke(NOW, "case", Some(name)).unwrap();
    }

    fn element(rt: &Runtime<Playground>, id: u32) -> &Element {
        rt.elements().iter().find(|e| e.id == id).unwrap()
    }

    fn press(rt: &mut Runtime<Playground>, id: u32) {
        assert!(rt.input(NOW, Event::Input(Input::Activate(id))).handled);
        assert_eq!(rt.take_error(), None);
    }

    fn tab_stops(rt: &mut Runtime<Playground>, reverse: bool) -> Vec<u32> {
        let mut stops = Vec::new();
        for _ in 0..=rt.elements().len() {
            rt.input(NOW, Event::Input(Input::Tab { reverse }));
            let id = rt.focused().unwrap();
            if stops.contains(&id) {
                return stops;
            }
            stops.push(id);
        }
        panic!("Tab never returned to an earlier control");
    }

    #[test]
    fn buttons_keep_independent_values_across_scroll_and_skip_disabled_targets() {
        let mut rt = page(Page::Buttons);
        assert_eq!(
            rt.system_controls().widget(100),
            Some(Widget::Button(ButtonFace::Push))
        );
        assert_eq!(
            rt.system_controls().widget(101),
            Some(Widget::Button(ButtonFace::Prominent))
        );
        press(&mut rt, 100);
        assert_eq!(element(&rt, 101).label, "Prominent");
        show(&mut rt, "Symbol and tooltip");
        press(&mut rt, 102);
        assert_eq!(element(&rt, 102).label, "Unfavorite");
        assert_eq!(
            rt.system_controls().widget(102),
            Some(Widget::Button(ButtonFace::Symbol("star.fill")))
        );
        show(&mut rt, "Disabled buttons");
        for id in [103, 1000, 1001, 1002] {
            assert!(!element(&rt, id).enabled);
            rt.input(NOW, Event::Input(Input::Activate(id)));
            assert_eq!(rt.model().get(id), 0);
        }
        show(&mut rt, "Keyboard focus");
        press(&mut rt, 111);
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(113));
        show(&mut rt, "Push button");
        assert_eq!(element(&rt, 100).label, "Activated");
    }

    #[test]
    fn flexible_buttons_cover_every_tint_and_size() {
        let mut rt = page(Page::Buttons);
        show(&mut rt, "Flexible tints");
        for (i, tint) in [Tint::Standard, Tint::Gray, Tint::Orange, Tint::Accent]
            .into_iter()
            .enumerate()
        {
            let id = 104 + i as u32;
            assert_eq!(
                rt.system_controls().widget(id),
                Some(Widget::Button(ButtonFace::Flexible(18., tint)))
            );
            press(&mut rt, id);
            assert_eq!(element(&rt, id).label, "456");
        }
        show(&mut rt, "Flexible sizes");
        for (id, size, height) in [(108, 13., 30.), (109, 17., 44.), (110, 22., 60.)] {
            assert_eq!(rt.bounds(id).unwrap().h, height);
            assert_eq!(
                rt.system_controls().widget(id),
                Some(Widget::Button(ButtonFace::Flexible(size, Tint::Gray)))
            );
        }
    }

    #[test]
    fn switches_have_distinct_defaults_and_a_clickable_label() {
        let mut rt = page(Page::Switches);
        assert_eq!(element(&rt, 120).role, Role::Toggle { checked: false });
        assert_eq!(element(&rt, 121).role, Role::Toggle { checked: true });
        press(&mut rt, 120);
        press(&mut rt, 121);
        assert_eq!(element(&rt, 120).role, Role::Toggle { checked: true });
        assert_eq!(element(&rt, 121).role, Role::Toggle { checked: false });
        show(&mut rt, "Clickable label");
        let r = rt.bounds(122).unwrap();
        let (x, y) = (r.x + 8., r.y + r.h * 0.5);
        for input in [Input::Press { x, y }, Input::Release { x, y }] {
            rt.input(NOW, Event::Input(input));
        }
        assert_eq!(element(&rt, 122).role, Role::Toggle { checked: true });
        show(&mut rt, "Keyboard focus");
        press(&mut rt, 125);
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(126));
        rt.input(NOW, Event::Input(Input::Space { repeated: false }));
        assert_eq!(element(&rt, 126).role, Role::Toggle { checked: true });
    }

    #[test]
    fn disabled_switches_ignore_label_and_switch_clicks_in_both_states() {
        let mut rt = page(Page::Switches);
        for (name, id, checked) in [("Disabled off", 128, false), ("Disabled on", 129, true)] {
            show(&mut rt, name);
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Switch));
            assert!(!element(&rt, id).enabled);
            assert!(!tab_stops(&mut rt, false).contains(&id));
            let r = rt.bounds(id).unwrap();
            let y = r.y + r.h * 0.5;
            for x in [r.x + 8., r.right() - 12.] {
                rt.input(NOW, Event::Input(Input::Press { x, y }));
                assert_eq!(rt.captured(), None);
                rt.input(NOW, Event::Input(Input::Release { x, y }));
            }
            rt.input(NOW, Event::Input(Input::Activate(id)));
            assert_eq!(element(&rt, id).role, Role::Toggle { checked });
            assert_eq!(rt.model().get(id), 0);
        }
    }

    #[test]
    fn disabled_segments_preserve_selection_and_skip_unavailable_tab_stops() {
        for (name, group, selected, enabled, focus) in [
            (
                "Disabled first segment",
                1070,
                1071,
                [false, true, true],
                Some(1071),
            ),
            (
                "Disabled middle segment",
                1073,
                1073,
                [true, false, true],
                Some(1073),
            ),
            (
                "Disabled selected segment",
                1076,
                1077,
                [true, false, true],
                Some(1076),
            ),
            ("All segments disabled", 1079, 1080, [false; 3], None),
        ] {
            let mut rt = page(Page::Segments);
            show(&mut rt, name);
            for (id, enabled) in (group..group + 3).zip(enabled) {
                assert_eq!(
                    rt.system_controls().widget(id),
                    Some(Widget::Segment(group))
                );
                assert_eq!(element(&rt, id).enabled, enabled);
                if !enabled {
                    rt.input(NOW, Event::Input(Input::Activate(id)));
                }
                assert_eq!(
                    element(&rt, id).role,
                    Role::Choice {
                        selected: id == selected
                    }
                );
            }
            assert_eq!(rt.model().get(group), 0);
            for reverse in [false, true] {
                let stops = tab_stops(&mut rt, reverse);
                let mut members = stops
                    .into_iter()
                    .filter(|id| (group..group + 3).contains(id));
                assert_eq!(members.next(), focus, "{name}");
                assert_eq!(members.next(), None);
            }
            if focus.is_some() {
                press(&mut rt, group + 2);
                assert_eq!(
                    element(&rt, group + 2).role,
                    Role::Choice { selected: true }
                );
                assert_eq!(
                    element(&rt, selected).role,
                    Role::Choice { selected: false }
                );
            }
        }
    }

    #[test]
    fn a_group_can_return_to_no_selection_without_changing_another_group() {
        let mut rt = page(Page::Segments);
        press(&mut rt, 142);
        show(&mut rt, "No selection");
        assert!(!element(&rt, 146).enabled);
        press(&mut rt, 144);
        assert_eq!(element(&rt, 144).role, Role::Choice { selected: true });
        press(&mut rt, 146);
        for id in 143..=145 {
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(143)));
            assert_eq!(element(&rt, id).role, Role::Choice { selected: false });
        }
        assert_eq!(rt.model().variant(Page::Segments), 2);
        show(&mut rt, "Five segments");
        press(&mut rt, 153);
        assert_eq!(rt.model().get(149), 4);
        show(&mut rt, "Keyboard navigation");
        press(&mut rt, 155);
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert!(!matches!(rt.focused(), Some(154..=156)));
        rt.input(NOW, Event::Input(Input::Tab { reverse: true }));
        assert_eq!(rt.focused(), Some(155));
    }

    #[test]
    fn clipped_controls_keep_their_actions_on_the_canvas() {
        for (p, name, id, key) in [
            (Page::Buttons, "Clipped button", 116, 116),
            (Page::Switches, "Clipped switch", 127, 127),
            (Page::Segments, "Clipped group", 1061, 1060),
        ] {
            let mut rt = page(p);
            show(&mut rt, name);
            assert!(rt.system_controls().widget(id).is_none());
            press(&mut rt, id);
            assert_eq!(rt.model().get(key), 1);
        }
    }

    #[test]
    fn glass_symbols_update_the_accessible_action_with_the_image() {
        let mut rt = page(Page::Glass);
        show(&mut rt, "Symbol buttons");
        for (id, tooltip, image) in [
            (185, "Unfavorite", "star.fill"),
            (186, "Unlike", "heart.fill"),
            (187, "Remove bookmark", "bookmark.fill"),
        ] {
            let original = element(&rt, id).label.clone();
            press(&mut rt, id);
            assert_eq!(element(&rt, id).label, tooltip);
            assert_eq!(
                rt.system_controls().widget(id),
                Some(Widget::Button(ButtonFace::Symbol(image)))
            );
            press(&mut rt, id);
            assert_eq!(element(&rt, id).label, original);
        }
    }

    #[test]
    fn glass_respects_clipping_and_reduced_transparency_without_removing_controls() {
        let mut rt = page(Page::Glass);
        let material = |rt: &Runtime<Playground>, id| {
            rt.system_controls()
                .decorations()
                .iter()
                .find(|d| d.0 == id && d.2 == Decoration::Glass)
                .map(|d| d.1)
        };
        let bar = material(&rt, 183).unwrap();
        for id in 180..=182 {
            let slot = rt.bounds(id).unwrap();
            assert_eq!(bar.intersection(slot), Some(slot));
        }
        rt.set_system_style(Some(SystemStyle {
            reduce_transparency: true,
            ..Default::default()
        }));
        assert!(rt.system_controls().decorations().is_empty());
        let scene = rt.draw_hosted(NOW, DrawOptions::default());
        assert!(
            scene
                .commands()
                .iter()
                .any(|cmd| matches!(cmd,scene::Command::Quad(q) if q.bounds==bar && q.fill.a==1.))
        );
        press(&mut rt, 182);
        assert_eq!(rt.model().variant(Page::Glass), 2);
        rt.set_system_style(Some(SystemStyle::default()));
        show(&mut rt, "Opaque fallback");
        assert!(material(&rt, 189).is_none());
        press(&mut rt, 188);
        assert!(material(&rt, 189).is_some());
        show(&mut rt, "Clipped material");
        assert!(material(&rt, 191).is_none());
        assert_eq!(
            rt.system_controls().widget(192),
            Some(Widget::Button(ButtonFace::Push))
        );
    }
}
