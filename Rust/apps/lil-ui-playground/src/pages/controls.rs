//! Independent examples of native controls and their actions.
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
        "Push and prominent buttons",
        50.,
        r#"let (text, face) = if prominent {
    ("Make standard", ButtonFace::Prominent)
} else { ("Make prominent", ButtonFace::Push) };
let button = Control::button(text, toggle_style);
ui.system_button(100, slot, button, face);"#,
    )
    .hint("Click either button to change its style. Space and Return also work."),
    Case::new(
        "Symbol and tooltip",
        48.,
        r#"let (text, icon) = if favorite {
    ("Unfavorite", "star.fill")
} else { ("Favorite", "star") };
let star = Control::button(text, toggle_favorite);
ui.system_button(102, slot, star,
    ButtonFace::Symbol(icon));"#,
    )
    .hint("Hover to read the action, then click the star to change it."),
    Case::new(
        "Disabled buttons",
        84.,
        r#"let lock = Command::Set(1003, 0);
let enabled = app.get(1003) == 1;
let button = Control::button("Lock", lock)
    .enabled(enabled);
ui.system_button(103, slot, button, ButtonFace::Push);"#,
    )
    .hint("Enable the row, then press any button to lock it again."),
    Case::new(
        "Flexible buttons",
        90.,
        r#"let (text, size, height) = if expanded {
    ("Shrink", 18., 56.)
} else { ("Expand", 13., 32.) };
let key = Control::button(text, toggle_size);
let face = ButtonFace::Flexible(size, Tint::Orange);
let r = centered(slot, 104., height);
ui.system_button(106, r, key, face);"#,
    )
    .hint("Click a button to change its height and text size together."),
];

const SWITCHES: &[Case] = &[
    Case::new(
        "On and off",
        78.,
        r#"let flip = |i| Command::Toggle(Page::Switches, i);
ui.system_switch(120, left, "Bold text", bold,
    flip(0));
ui.system_switch(121, right, "Large text", large,
    flip(1));"#,
    )
    .hint("Click a label or its switch to change the sample text."),
    Case::new(
        "Disabled switches",
        82.,
        r#"let enabled = app.checked(Page::Switches, 2);
let toggle = Control::toggle("Show grid", grid, flip)
    .enabled(enabled);
ui.system_switch_control(128, left, toggle);"#,
    )
    .hint("Turn on “Allow changes” to edit both settings. Tab skips locked rows."),
];

const SEGMENTS: &[Case] = &[
    Case::new(
        "Single selection",
        76.,
        r#"let pick = |i| Command::Select(Page::Segments, i);
let id = 140 + app.variant(Page::Segments) as u32;
ui.segmented(r, [(140, "Left", pick(0)),
    (141, "Center", pick(1)), (142, "Right", pick(2))],
    Some(id));"#,
    )
    .hint("Tab to the group and press ← or → to change the alignment."),
    Case::new(
        "No selection",
        52.,
        r#"let id = app.get(143) as u32;
let choices = presets.map(|(id, text)| {
    (id, text, Command::Set(143, id as usize))
});
ui.segmented(r, choices, (id != 0).then_some(id));"#,
    )
    .hint("Choose a zoom preset, then click Clear to remove the selection."),
    Case::new(
        "Disabled segments",
        86.,
        r#"let labels = ["PNG", "JPEG", "TIFF"];
ui.segmented_controls(r, [0, 1, 2].map(|i| {
    let pick = Command::Set(1073, i);
    let choice = Control::choice(labels[i],
        selected == i, pick);
    (1073 + i as u32, choice.enabled(available[i]))
}));"#,
    )
    .hint("Switch off any format, including the selected one. Arrows skip it."),
];

const GLASS: &[Case] = &[
    Case::new(
        "Segmented toolbar",
        110.,
        r#"if solid || !ui.decorate(183, bar, Decoration::Glass) {
    let fill = Color { a: 1., ..s.control };
    ui.quad(bar, fill, 22., 1., s.separator);
}
ui.segmented(group, choices, Some(selected));"#,
    )
    .hint("Try a solid background. Reduce Transparency keeps it on."),
    Case::new(
        "Symbol buttons",
        76.,
        r#"if !ui.decorate(184, bar, Decoration::Glass) {
    ui.quad(bar, fill, 22., 1., s.separator);
}
let face = ButtonFace::Symbol(icon);
ui.system_button(185, slot, button, face);"#,
    )
    .hint("Click the icons to toggle them independently on a shared background."),
];

fn flip(app: &Playground, id: u32) -> Command {
    Command::Set(id, usize::from(app.get(id) == 0))
}

fn symbol_button(
    app: &Playground,
    ui: &mut Ui<Command>,
    id: u32,
    slot: Rect,
    off: (&str, &'static str),
    on: (&str, &'static str),
) {
    let (title, icon) = if app.get(id) == 0 { off } else { on };
    let button = Control::button(title, flip(app, id));
    ui.system_button(id, slot, button, ButtonFace::Symbol(icon));
}

fn buttons(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    use ButtonFace::*;
    match index {
        0 => {
            let slots = row(centered(area, 338., 34.), 14., [Weight(1.); 2]);
            for (i, slot) in slots.into_iter().enumerate() {
                let prominent = app.checked(Page::Buttons, i) ^ (i == 1);
                let (text, face) = if prominent {
                    ("Make standard", Prominent)
                } else {
                    ("Make prominent", Push)
                };
                let button = Control::button(text, Command::Toggle(Page::Buttons, i));
                ui.system_button(100 + i as u32, slot, button, face);
            }
        }
        1 => symbol_button(
            app,
            ui,
            102,
            centered(area, 46., 36.),
            ("Favorite", "star"),
            ("Unfavorite", "star.fill"),
        ),
        2 => {
            let [buttons, toggle] = column(centered(area, 370., 78.), 8., [Fixed(38.), Fixed(32.)]);
            let slots = row(
                buttons,
                10.,
                [Weight(1.), Weight(1.), Fixed(46.), Weight(1.)],
            );
            let enabled = app.get(1003) != 0;
            let lock = || Control::button("Lock", Command::Set(1003, 0)).enabled(enabled);
            for ((id, face), slot) in [
                (103, Push),
                (1000, Prominent),
                (1001, Symbol("lock")),
                (1002, Flexible(15., Tint::Accent)),
            ]
            .into_iter()
            .zip(slots)
            {
                ui.system_button(id, slot, lock(), face);
            }
            ui.system_switch(
                1003,
                centered(toggle, 198., 32.),
                "Enable buttons",
                enabled,
                flip(app, 1003),
            );
        }
        3 => {
            let slots = row(centered(area, 446., 82.), 10., [Weight(1.); 4]);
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
                let [top, caption] = column(slots[i], 6., [Weight(1.), Fixed(18.)]);
                let expanded = (app.get(id) != 0) ^ (i % 2 == 1);
                let (text, size, height) = if expanded {
                    ("Shrink", 18., 56.)
                } else {
                    ("Expand", 13., 32.)
                };
                let key = Control::button(text, flip(app, id));
                let r = centered(top, 104., height);
                ui.system_button(id, r, key, Flexible(size, tint));
                ui.label(
                    1010 + i as u32,
                    caption,
                    name,
                    s.caption.max(11.),
                    s.secondary,
                    false,
                    Align::Center,
                );
            }
        }
        _ => unreachable!(),
    }
}

fn switches(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let [top, bottom] = column(centered(area, 394., 76.), 8., [Weight(1.); 2]);
    let slots = row(top, 32., [Weight(1.); 2]);
    match index {
        0 => {
            let bold = app.checked(Page::Switches, 0);
            let large = !app.checked(Page::Switches, 1);
            let flip = |bit| Command::Toggle(Page::Switches, bit);
            ui.system_switch(120, slots[0], "Bold text", bold, flip(0));
            ui.system_switch(121, slots[1], "Large text", large, flip(1));
            let size = if large { 22. } else { 14. };
            ui.label(
                123,
                bottom,
                "Sample text",
                size,
                s.text,
                bold,
                Align::Center,
            );
        }
        1 => {
            let enabled = app.checked(Page::Switches, 2);
            let grid = Control::toggle("Show grid", app.get(128) != 0, flip(app, 128));
            let snap = Control::toggle("Snap to grid", app.get(129) == 0, flip(app, 129));
            ui.system_switch_control(128, slots[0], grid.enabled(enabled));
            ui.system_switch_control(129, slots[1], snap.enabled(enabled));
            ui.system_switch(
                122,
                centered(bottom, 194., 34.),
                "Allow changes",
                enabled,
                Command::Toggle(Page::Switches, 2),
            );
        }
        _ => unreachable!(),
    }
}

fn segments(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    match index {
        0 => {
            let pick = |i| Command::Select(Page::Segments, i);
            let [group, sample] = column(centered(area, 326., 68.), 8., [Fixed(34.), Weight(1.)]);
            let selected = app.variant(Page::Segments);
            let id = 140 + selected as u32;
            ui.segmented(
                group,
                [
                    (140, "Left", pick(0)),
                    (141, "Center", pick(1)),
                    (142, "Right", pick(2)),
                ],
                Some(id),
            );
            let align = [Align::Left, Align::Center, Align::Right][selected];
            ui.label(154, sample, "Sample text", s.body, s.text, false, align);
        }
        1 => {
            let [options, clear] = row(centered(area, 442., 34.), 12., [Weight(1.), Fixed(78.)]);
            let presets = [
                (143, "25%"),
                (144, "50%"),
                (145, "100%"),
                (147, "150%"),
                (148, "200%"),
            ];
            let id = app.get(143) as u32;
            let choices = presets.map(|(id, name)| (id, name, Command::Set(143, id as usize)));
            ui.segmented(options, choices, (id != 0).then_some(id));
            ui.system_button(
                146,
                clear,
                Control::button("Clear", Command::Set(143, 0)).enabled(id != 0),
                ButtonFace::Push,
            );
        }
        2 => {
            let [options, switches] = column(centered(area, 390., 78.), 10., [Weight(1.); 2]);
            let labels = ["PNG", "JPEG", "TIFF"];
            let available = [app.get(1083) == 0, app.get(1084) != 0, app.get(1085) == 0];
            let selected = app.get(1073);
            ui.segmented_controls(
                options,
                [0, 1, 2].map(|i| {
                    let pick = Command::Set(1073, i);
                    let choice = Control::choice(labels[i], selected == i, pick);
                    (1073 + i as u32, choice.enabled(available[i]))
                }),
            );
            for (i, slot) in row(switches, 0., [Weight(1.); 3]).into_iter().enumerate() {
                let id = 1083 + i as u32;
                ui.system_switch(
                    id,
                    centered(slot, 110., 34.),
                    labels[i],
                    available[i],
                    flip(app, id),
                );
            }
        }
        _ => unreachable!(),
    }
}

fn glass(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let [panel, toggle] = if index == 0 {
        column(area, 6., [Weight(1.), Fixed(32.)])
    } else {
        [area, Rect::default()]
    };
    // Contrasting swatches make the material easier to distinguish from the solid background.
    let sample = centered(panel, 430., panel.h);
    for (r, color) in row(sample, 0., [Weight(1.); 4])
        .into_iter()
        .zip([s.blue, s.purple, s.red, s.orange])
    {
        ui.with_clip(r, |ui| ui.fill(sample, s.control.mix(color, 0.54), 10.));
    }
    let bar = centered(panel, if index == 0 { 304. } else { 222. }, 52.);
    let opaque = s.reduce_transparency || ui.system_style().is_none();
    let solid = index == 0 && (opaque || app.get(188) != 0);
    if solid || !ui.decorate(183 + index as u32, bar, Decoration::Glass) {
        let fill = Color { a: 1., ..s.control };
        ui.quad(bar, fill, 22., 1., s.separator);
    }
    match index {
        0 => {
            let pick = |i| Command::Select(Page::Glass, i);
            let selected = 180 + app.variant(Page::Glass) as u32;
            ui.segmented(
                bar.inset(9.),
                [
                    (180, "Icons", pick(0)),
                    (181, "List", pick(1)),
                    (182, "Columns", pick(2)),
                ],
                Some(selected),
            );
            let toggle_solid = Control::toggle("Use solid background", solid, flip(app, 188));
            ui.system_switch_control(
                188,
                centered(toggle, 236., 32.),
                toggle_solid.enabled(!opaque),
            );
        }
        1 => {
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
                symbol_button(app, ui, 185 + i as u32, slots[i], off, on);
            }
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
            text: Color::rgb(0x181818),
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
    fn face_changes_preserve_ids_and_keyboard_focus() {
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
        assert_eq!(
            rt.system_controls().widget(100),
            Some(Widget::Button(ButtonFace::Prominent))
        );
        assert_eq!(element(&rt, 101).label, "Make standard");
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(101));
        rt.input(NOW, Event::Input(Input::Return { repeated: false }));
        assert_eq!(
            rt.system_controls().widget(101),
            Some(Widget::Button(ButtonFace::Push))
        );
        show(&mut rt, "Symbol and tooltip");
        press(&mut rt, 102);
        assert_eq!(element(&rt, 102).label, "Unfavorite");
        assert_eq!(
            rt.system_controls().widget(102),
            Some(Widget::Button(ButtonFace::Symbol("star.fill")))
        );
        show(&mut rt, "Push and prominent buttons");
        assert_eq!(element(&rt, 100).label, "Make standard");
    }

    #[test]
    fn each_button_can_lock_the_row() {
        let mut rt = page(Page::Buttons);
        show(&mut rt, "Disabled buttons");
        for id in [103, 1000, 1001, 1002] {
            assert!(!element(&rt, id).enabled);
            assert!(!tab_stops(&mut rt, false).contains(&id));
            press(&mut rt, 1003);
            assert!(element(&rt, id).enabled);
            press(&mut rt, id);
            assert_eq!(rt.model().get(1003), 0);
        }
    }

    #[test]
    fn flexible_buttons_change_height_and_font_together() {
        let mut rt = page(Page::Buttons);
        show(&mut rt, "Flexible buttons");
        for (i, tint) in [Tint::Standard, Tint::Gray, Tint::Orange, Tint::Accent]
            .into_iter()
            .enumerate()
        {
            let id = 104 + i as u32;
            for expanded in [i % 2 == 1, i % 2 == 0] {
                let (size, height) = if expanded { (18., 56.) } else { (13., 32.) };
                assert_eq!(rt.bounds(id).unwrap().h, height);
                assert_eq!(
                    rt.system_controls().widget(id),
                    Some(Widget::Button(ButtonFace::Flexible(size, tint)))
                );
                press(&mut rt, id);
            }
        }
    }

    #[test]
    fn switch_labels_and_keyboard_activation_share_the_same_value() {
        let mut rt = page(Page::Switches);
        assert_eq!(element(&rt, 120).role, Role::Toggle { checked: false });
        assert_eq!(element(&rt, 121).role, Role::Toggle { checked: true });
        assert!(rt.draw(NOW).commands().iter().any(|command| matches!(
            command, scene::Command::Text(t) if t.text == "Sample text" && !t.bold && t.size == 22.
        )));
        let r = rt.bounds(120).unwrap();
        let (x, y) = (r.x + 8., r.y + r.h * 0.5);
        for input in [Input::Press { x, y }, Input::Release { x, y }] {
            rt.input(NOW, Event::Input(input));
        }
        assert_eq!(element(&rt, 120).role, Role::Toggle { checked: true });
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(121));
        rt.input(NOW, Event::Input(Input::Space { repeated: false }));
        assert_eq!(element(&rt, 121).role, Role::Toggle { checked: false });
        assert!(rt.draw(NOW).commands().iter().any(|command| matches!(
            command, scene::Command::Text(t) if t.text == "Sample text" && t.bold && t.size == 14.
        )));
    }

    #[test]
    fn locking_switches_preserves_values_and_ignores_clicks() {
        let mut rt = page(Page::Switches);
        show(&mut rt, "Disabled switches");
        for (id, checked) in [(128, false), (129, true)] {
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
            press(&mut rt, 122);
            press(&mut rt, id);
            press(&mut rt, 122);
            assert_eq!(element(&rt, id).role, Role::Toggle { checked: !checked });
        }
    }

    #[test]
    fn disabling_the_selected_segment_preserves_its_value_and_moves_tab_focus() {
        let mut rt = page(Page::Segments);
        show(&mut rt, "Disabled segments");
        for (toggle, focus) in [
            (None, Some(1073)),
            (Some(1083), Some(1075)),
            (Some(1085), None),
            (Some(1084), Some(1074)),
        ] {
            if let Some(id) = toggle {
                press(&mut rt, id);
            }
            for id in 1073..=1075 {
                assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(1073)));
                let checked = element(&rt, id).enabled;
                assert_eq!(element(&rt, id + 10).role, Role::Toggle { checked });
                if !checked {
                    rt.input(NOW, Event::Input(Input::Activate(id)));
                }
            }
            assert_eq!(element(&rt, 1073).role, Role::Choice { selected: true });
            for reverse in [false, true] {
                let mut stops = tab_stops(&mut rt, reverse)
                    .into_iter()
                    .filter(|id| (1073..=1075).contains(id));
                assert_eq!(stops.next(), focus);
                assert_eq!(stops.next(), None);
            }
        }
        press(&mut rt, 1074);
        assert_eq!(element(&rt, 1074).role, Role::Choice { selected: true });
    }

    #[test]
    fn clearing_zoom_preserves_alignment() {
        let mut rt = page(Page::Segments);
        for (id, align) in [
            (140, Align::Left),
            (141, Align::Center),
            (142, Align::Right),
        ] {
            press(&mut rt, id);
            assert!(rt.draw(NOW).commands().iter().any(|command| matches!(
                command, scene::Command::Text(t) if t.text == "Sample text" && t.align == align
            )));
        }
        rt.input(NOW, Event::Input(Input::Tab { reverse: true }));
        assert!(!matches!(rt.focused(), Some(140..=142)));
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(142));
        show(&mut rt, "No selection");
        assert!(!element(&rt, 146).enabled);
        for id in [143, 144, 145, 147, 148] {
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(143)));
            press(&mut rt, id);
            assert_eq!(element(&rt, id).role, Role::Choice { selected: true });
            press(&mut rt, 146);
            assert_eq!(element(&rt, id).role, Role::Choice { selected: false });
        }
        assert_eq!(rt.model().variant(Page::Segments), 2);
    }

    fn material(rt: &Runtime<Playground>, id: u32) -> Option<Rect> {
        rt.system_controls()
            .decorations()
            .iter()
            .find(|d| d.0 == id && d.2 == Decoration::Glass)
            .map(|d| d.1)
    }

    fn scroll(rt: &mut Runtime<Playground>, delta: f32) {
        let v = rt.model().sections.viewport;
        let event = Event::Scroll {
            x: v.x + v.w / 2.,
            y: v.y + v.h / 2.,
            delta,
        };
        assert!(rt.input(NOW, event).handled);
    }

    #[test]
    fn scrolling_glass_under_the_header_clips_hits_without_changing_the_material() {
        let mut rt = page(Page::Glass);
        let viewport = rt.model().sections.viewport;
        let bar = material(&rt, 183).unwrap();
        let list = rt.bounds(181).unwrap();
        let distance = bar.y + bar.h / 2. - viewport.y;
        scroll(&mut rt, distance);

        let moved = bar.translated(0., -distance);
        assert_eq!(material(&rt, 183), Some(moved));
        for id in 180..=182 {
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(180)));
        }
        let visible = rt.bounds(181).unwrap();
        assert_eq!((visible.y, visible.h), (viewport.y, list.h / 2.));
        let frame = rt.draw_hosted(NOW, DrawOptions::default());
        assert!(!frame.commands().iter().any(|cmd| matches!(cmd,
            scene::Command::Quad(q) if q.bounds == moved
        )));

        let x = visible.x + visible.w / 2.;
        for (y, selected) in [(viewport.y - 1., 0), (viewport.y + 1., 1)] {
            for input in [Input::Press { x, y }, Input::Release { x, y }] {
                rt.input(NOW, Event::Input(input));
            }
            assert_eq!(rt.model().variant(Page::Glass), selected);
        }
        scroll(&mut rt, -distance);
        assert_eq!(material(&rt, 183), Some(bar));
        assert_eq!(rt.bounds(181), Some(list));
        assert_eq!(rt.focused(), Some(181));

        // When the whole bar leaves the viewport, the switch below it
        // is still visible and should keep its native presentation.
        let toggle = rt.bounds(188).unwrap();
        scroll(&mut rt, toggle.y + toggle.h / 2. - viewport.y);
        assert_eq!(material(&rt, 183), None);
        assert_eq!(rt.system_controls().widget(181), None);
        assert_eq!(rt.bounds(181), None);
        assert_eq!(rt.system_controls().widget(188), Some(Widget::Switch));
        assert_eq!(rt.bounds(188).unwrap().h, toggle.h / 2.);
    }

    #[test]
    fn partial_copy_and_symbol_buttons_keep_their_native_faces_and_actions() {
        let mut rt = page(Page::Buttons);
        show(&mut rt, "Symbol and tooltip");
        let top = rt.model().sections.viewport.y;
        let copy = rt.bounds(9018).unwrap();
        scroll(&mut rt, copy.y + copy.h / 2. - top);
        assert_eq!(rt.bounds(9018).unwrap().h, copy.h / 2.);
        assert_eq!(
            rt.system_controls().widget(9018),
            Some(Widget::Button(ButtonFace::Push))
        );
        press(&mut rt, 9018);
        assert_eq!(rt.take_clipboard_text().as_deref(), Some(BUTTONS[1].code));

        let star = rt.bounds(102).unwrap();
        scroll(&mut rt, star.y + star.h / 2. - top);
        assert_eq!(rt.bounds(9018), None);
        assert_eq!(rt.bounds(102).unwrap().h, star.h / 2.);
        assert_eq!(
            rt.system_controls().widget(102),
            Some(Widget::Button(ButtonFace::Symbol("star")))
        );
        press(&mut rt, 102);
        assert_eq!(
            rt.system_controls().widget(102),
            Some(Widget::Button(ButtonFace::Symbol("star.fill")))
        );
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
    fn solid_background_and_reduced_transparency_preserve_the_toolbar() {
        let mut rt = page(Page::Glass);
        let bar = material(&rt, 183).unwrap();
        for id in 180..=182 {
            let slot = rt.bounds(id).unwrap();
            assert_eq!(bar.intersection(slot), Some(slot));
        }
        // The first point behind the header should leave glass intact.
        // Reduce Transparency or an explicit choice can still override it.
        let viewport = rt.model().sections.viewport;
        let offset = bar.y - viewport.y + 1.;
        scroll(&mut rt, offset);
        let bar = bar.translated(0., -offset);
        assert_eq!(material(&rt, 183), Some(bar));
        rt.set_system_style(Some(SystemStyle {
            reduce_transparency: true,
            ..Default::default()
        }));
        assert!(rt.system_controls().decorations().is_empty());
        assert!(!element(&rt, 188).enabled);
        assert_eq!(element(&rt, 188).role, Role::Toggle { checked: true });
        let scene = rt.draw_hosted(NOW, DrawOptions::default());
        assert!(
            scene
                .commands()
                .iter()
                .any(|cmd| matches!(cmd, scene::Command::Quad(q)
                    if q.bounds == bar && q.fill.a == 1. && Some(q.clip) == bar.intersection(viewport)))
        );
        press(&mut rt, 182);
        assert_eq!(rt.model().variant(Page::Glass), 2);
        rt.set_system_style(Some(SystemStyle::default()));
        assert!(element(&rt, 188).enabled);
        assert_eq!(element(&rt, 188).role, Role::Toggle { checked: false });
        press(&mut rt, 188);
        assert!(material(&rt, 183).is_none());
        assert_eq!(rt.system_controls().widget(182), Some(Widget::Segment(180)));
        press(&mut rt, 188);
        assert_eq!(material(&rt, 183), Some(bar));
        assert_eq!(element(&rt, 182).role, Role::Choice { selected: true });
    }
}
