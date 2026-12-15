//! Each example registers its own native menu over a plain, labeled region.
//! IDs belong to the menu commands themselves, so there are no proxy buttons.
use super::*;
use lil_ui::MenuItem;

pub(super) fn cases(_page: Page) -> &'static [Case] {
    const CASES: &[Case] = &[
        Case::new(
            "Basic actions",
            64.,
            r#"let pick = |n| Command::Select(Page::Menus, n);
ui.context_menu(163, bounds, [
    MenuItem::new(160, "Red", pick(1)),
    MenuItem::new(161, "Green", pick(2)),
    MenuItem::new(162, "Blue", pick(3)),
]);"#,
        ),
        Case::new(
            "SF Symbols",
            64.,
            r#"let pick = |n| Command::Set(2000, n);
let circle = MenuItem::new(2002, "Circle", pick(1));
let star = MenuItem::new(2003, "Star", pick(2));
ui.context_menu(2000, bounds, [
    circle.symbol("circle"), star.symbol("star"),
]);"#,
        ),
        Case::new(
            "Disabled items",
            64.,
            r#"let n = app.get(2010);
let down = Command::Set(2010, n.saturating_sub(1));
let up = Command::Set(2010, n + 1);
let a = MenuItem::new(2012, "Decrease", down);
let b = MenuItem::new(2013, "Increase", up);
let items = [a.enabled(n > 0), b.enabled(n < 5)];
ui.context_menu(2010, bounds, items);"#,
        ),
        Case::new(
            "Group labels and separators",
            64.,
            r#"let pick = |n| Command::Set(2020, n);
ui.context_menu(2020, bounds, [
    MenuItem::header("Warm"),
    MenuItem::new(2022, "Orange", pick(1)),
    MenuItem::separator(), MenuItem::header("Cool"),
    MenuItem::new(2023, "Blue", pick(2)),
]);"#,
        ),
        Case::new(
            "Checkbox items",
            64.,
            r#"let flags = app.get(2030);
let toggle = |bit| Command::Set(2030, flags ^ bit);
let bold = MenuItem::new(2032, "Bold", toggle(1));
let italic = MenuItem::new(2033, "Italic", toggle(2));
let a = bold.checked(flags & 1 != 0);
let b = italic.checked(flags & 2 != 0);
ui.context_menu(2030, bounds, [a, b]);"#,
        ),
        Case::new(
            "Mixed checkmark",
            64.,
            r#"let flags = app.get(2040) ^ 1;
let next = if flags == 3 { 0 } else { 3 };
let toggle = Command::Set(2040, next ^ 1);
let all = MenuItem::new(2042, "All", toggle);
let all = if flags.count_ones() == 1 { all.mixed() }
    else { all.checked(flags == 3) };
ui.context_menu(2040, bounds, [all]);"#,
        ),
        Case::new(
            "Radio items",
            64.,
            r#"let pick = |n| Command::Set(2050, n);
let list = ["Small", "Medium", "Large"];
let rows = list.into_iter().enumerate().map(|(i, s)| {
    MenuItem::new(2052 + i as u32, s, pick(i))
        .radio(i == app.get(2050))
});
ui.context_menu(2050, bounds, rows);"#,
        ),
        Case::new(
            "Submenu",
            64.,
            r#"let pick = |n| Command::Set(2060, n);
let size = MenuItem::submenu("Size", [
    MenuItem::new(2062, "Small", pick(1)),
    MenuItem::new(2063, "Large", pick(2)),
]);
let reset = MenuItem::new(2064, "Default", pick(0));
ui.context_menu(2060, bounds, [size, reset]);"#,
        ),
        Case::new(
            "Nested submenus",
            64.,
            r#"let cmd = |n: u32, s| MenuItem::new(2071 + n, s,
    Command::Set(2070, n as usize));
let sub = MenuItem::submenu;
let a = sub("Warm", [cmd(1, "Red"), cmd(2, "Orange")]);
let b = sub("Cool", [cmd(3, "Blue"), cmd(4, "Green")]);
let color = sub("Color", [a, b]);
ui.context_menu(2070, bounds, [color]);"#,
        ),
        Case::new(
            "Disabled and empty submenus",
            64.,
            r#"let pick = Command::Set(2080, 1);
let item = MenuItem::new(2082, "Select", pick);
ui.context_menu(2080, bounds, [
    MenuItem::submenu("Disabled", [item])
        .enabled(false),
    MenuItem::submenu("Empty", []),
]);"#,
        ),
        Case::new(
            "Shared selection across triggers",
            64.,
            r#"let checked = app.get(2090) != 0;
let toggle = Command::Set(2090, usize::from(!checked));
for (id, bounds) in [(2090, left), (2095, right)] {
    let item = MenuItem::new(id + 2, "Check", toggle)
        .checked(checked);
    ui.context_menu(id, bounds, [item]);
}"#,
        ),
        Case::new(
            "Different menus per trigger",
            64.,
            r#"let item = MenuItem::new;
let a = item(2102, "Red", Command::Set(2100, 1));
let b = item(2103, "Blue", Command::Set(2100, 2));
let c = item(2107, "Circle", Command::Set(2105, 1));
let d = item(2108, "Square", Command::Set(2105, 2));
ui.context_menu(2100, left, [a, b]);
ui.context_menu(2105, right, [c, d]);"#,
        ),
        Case::new(
            "Repeated labels",
            64.,
            r#"let pick = |n| Command::Set(2110, n);
let a = MenuItem::new(2112, "Select", pick(1));
let b = MenuItem::new(2113, "Select", pick(2));
ui.context_menu(2110, bounds, [
    MenuItem::submenu("First", [a]),
    MenuItem::submenu("Second", [b]),
]);"#,
        ),
        Case::new(
            "Destructive action",
            64.,
            r#"let n = app.get(2120);
let set = |v| Command::Set(2120, v);
let add = MenuItem::new(2122, "Add one", set(n + 1));
let clear = MenuItem::new(2123, "Clear count", set(0))
    .symbol("trash").destructive().enabled(n > 0);
let items = [add, MenuItem::separator(), clear];
ui.context_menu(2120, bounds, items);"#,
        ),
        Case::new(
            "Dismiss without selecting",
            64.,
            r#"let n = app.get(2130);
let add = Command::Set(2130, n + 1);
ui.context_menu(2130, bounds, [
    MenuItem::new(2132, "Add one", add),
]);"#,
        ),
        Case::new(
            "Long menu",
            64.,
            r#"let selected = app.get(2140);
let items = (1..=100).map(|i| {
    let pick = Command::Set(2140, i as usize);
    MenuItem::new(2150 + i, i.to_string(), pick)
        .radio(i as usize == selected)
});
ui.context_menu(2140, bounds, items);"#,
        ),
        Case::new(
            "Disabled indicators",
            64.,
            r#"let item = |id, label| MenuItem::new(id, label,
    Command::Set(2260, (id - 2261) as usize));
ui.context_menu(2260, bounds, [
    item(2262, "Checked").checked(true).enabled(false),
    item(2263, "Mixed").mixed().enabled(false),
    item(2264, "Selected").radio(true).enabled(false),
]);"#,
        ),
        Case::new(
            "Missing symbol",
            64.,
            r#"let add = Command::Set(2270, app.get(2270) + 1);
let item = MenuItem::new(2272, "Add one", add)
    .symbol("missing.symbol");
ui.context_menu(2270, bounds, [item]);"#,
        ),
        Case::new(
            "Unicode labels",
            64.,
            r#"let pick = |n| Command::Set(2280, n);
ui.context_menu(2280, bounds, [
    MenuItem::new(2282, "Café", pick(1)),
    MenuItem::new(2283, "東京", pick(2)),
    MenuItem::new(2284, "مرحبًا", pick(3)),
]);"#,
        ),
        Case::new(
            "Overlapping regions",
            64.,
            r#"let areas = [(2290, a, "A"), (2295, b, "B")];
for (id, area, name) in areas {
    let add = Command::Set(id, app.get(id) + 1);
    let title = MenuItem::header(name);
    let item = MenuItem::new(id + 2, "Add one", add);
    ui.context_menu(id, area, [title, item]);
}"#,
        ),
        Case::new(
            "Clipped region",
            64.,
            r#"let add = Command::Set(2300, app.get(2300) + 1);
let item = MenuItem::new(2302, "Add one", add);
ui.with_clip(visible, |ui| {
    ui.context_menu(2300, full, [item]);
});"#,
        ),
    ];
    CASES
}

fn target(
    ui: &mut Ui<Command>,
    area: Rect,
    s: SystemStyle,
    owner: u32,
    status: impl Into<String>,
) -> Rect {
    let bounds = centered(area, 280., 64.);
    let edge = if s.increase_contrast {
        s.text
    } else {
        s.separator
    };
    ui.quad(bounds, s.content, 8., 1., edge);
    let status = status.into();
    let [title, detail] = column(
        centered(bounds, bounds.w - 12., 40.),
        2.,
        [Fixed(20.), Fixed(18.)],
    );
    ui.label(
        owner,
        if status.is_empty() { bounds } else { title },
        "Right-click here",
        s.body,
        s.text,
        false,
        Align::Center,
    );
    if !status.is_empty() {
        ui.label(
            owner + 1,
            detail,
            status,
            s.caption.max(12.),
            s.secondary,
            false,
            Align::Center,
        );
    }
    bounds
}

pub(super) fn draw(
    app: &Playground,
    ui: &mut Ui<Command>,
    area: Rect,
    s: SystemStyle,
    index: usize,
) {
    match index {
        0 => {
            let pick = |n| Command::Select(Page::Menus, n);
            let selection = ["", "Red", "Green", "Blue"][app.variant(Page::Menus)];
            let bounds = target(ui, area, s, 163, selection);
            ui.context_menu(
                163,
                bounds,
                [
                    MenuItem::new(160, "Red", pick(1)),
                    MenuItem::new(161, "Green", pick(2)),
                    MenuItem::new(162, "Blue", pick(3)),
                ],
            );
        }
        1 => {
            let pick = |n| Command::Set(2000, n);
            let selection = ["", "Circle", "Star"][app.get(2000)];
            let bounds = target(ui, area, s, 2000, selection);
            let circle = MenuItem::new(2002, "Circle", pick(1));
            let star = MenuItem::new(2003, "Star", pick(2));
            ui.context_menu(2000, bounds, [circle.symbol("circle"), star.symbol("star")]);
        }
        2 => {
            let n = app.get(2010);
            let bounds = target(ui, area, s, 2010, format!("{n} of 5"));
            let down = Command::Set(2010, n.saturating_sub(1));
            let up = Command::Set(2010, n + 1);
            ui.context_menu(
                2010,
                bounds,
                [
                    MenuItem::new(2012, "Decrease", down).enabled(n > 0),
                    MenuItem::new(2013, "Increase", up).enabled(n < 5),
                ],
            );
        }
        3 => {
            let pick = |n| Command::Set(2020, n);
            let selection = ["", "Warm · Orange", "Cool · Blue"][app.get(2020)];
            let bounds = target(ui, area, s, 2020, selection);
            ui.context_menu(
                2020,
                bounds,
                [
                    MenuItem::header("Warm"),
                    MenuItem::new(2022, "Orange", pick(1)),
                    MenuItem::separator(),
                    MenuItem::header("Cool"),
                    MenuItem::new(2023, "Blue", pick(2)),
                ],
            );
        }
        4 => {
            let flags = app.get(2030);
            let toggle = |bit| Command::Set(2030, flags ^ bit);
            let selection = ["Neither checked", "Bold", "Italic", "Bold · Italic"][flags];
            let bounds = target(ui, area, s, 2030, selection);
            ui.context_menu(
                2030,
                bounds,
                [
                    MenuItem::new(2032, "Bold", toggle(1)).checked(flags & 1 != 0),
                    MenuItem::new(2033, "Italic", toggle(2)).checked(flags & 2 != 0),
                ],
            );
        }
        5 => {
            // Store changes relative to one checked item, so reset restores the mixed state.
            let flags = app.get(2040) ^ 1;
            let set = |bits| Command::Set(2040, bits ^ 1);
            let bounds = target(
                ui,
                area,
                s,
                2040,
                format!("{} of 2 checked", flags.count_ones()),
            );
            let toggle_all = set(if flags == 3 { 0 } else { 3 });
            let all = MenuItem::new(2042, "All", toggle_all);
            let all = match flags {
                0 => all.checked(false),
                3 => all.checked(true),
                _ => all.mixed(),
            };
            let first = MenuItem::new(2043, "First", set(flags ^ 1)).checked(flags & 1 != 0);
            let second = MenuItem::new(2044, "Second", set(flags ^ 2)).checked(flags & 2 != 0);
            ui.context_menu(2040, bounds, [all, first, second]);
        }
        6 => {
            let selected = app.get(2050);
            let pick = |i| Command::Set(2050, i);
            let labels = ["Small", "Medium", "Large"];
            let bounds = target(ui, area, s, 2050, labels[selected]);
            let items = labels.into_iter().enumerate().map(|(i, label)| {
                MenuItem::new(2052 + i as u32, label, pick(i)).radio(i == selected)
            });
            ui.context_menu(2050, bounds, items);
        }
        7 => {
            let pick = |n| Command::Set(2060, n);
            let selection = ["Default", "Small", "Large"][app.get(2060)];
            let bounds = target(ui, area, s, 2060, selection);
            ui.context_menu(
                2060,
                bounds,
                [
                    MenuItem::submenu(
                        "Size",
                        [
                            MenuItem::new(2062, "Small", pick(1)),
                            MenuItem::new(2063, "Large", pick(2)),
                        ],
                    ),
                    MenuItem::new(2064, "Default", pick(0)),
                ],
            );
        }
        8 => {
            let pick = |n| Command::Set(2070, n);
            let selection = [
                "",
                "Warm · Red",
                "Warm · Orange",
                "Cool · Blue",
                "Cool · Green",
            ][app.get(2070)];
            let bounds = target(ui, area, s, 2070, selection);
            let red = MenuItem::new(2072, "Red", pick(1));
            let orange = MenuItem::new(2073, "Orange", pick(2));
            let blue = MenuItem::new(2074, "Blue", pick(3));
            let green = MenuItem::new(2075, "Green", pick(4));
            let color = MenuItem::submenu(
                "Color",
                [
                    MenuItem::submenu("Warm", [red, orange]),
                    MenuItem::submenu("Cool", [blue, green]),
                ],
            );
            ui.context_menu(2070, bounds, [color]);
        }
        9 => {
            let bounds = target(ui, area, s, 2080, "Both submenus are unavailable");
            let item = MenuItem::new(2082, "Select", Command::Set(2080, 1));
            ui.context_menu(
                2080,
                bounds,
                [
                    MenuItem::submenu("Disabled", [item]).enabled(false),
                    MenuItem::submenu("Empty", []),
                ],
            );
        }
        10 => {
            let checked = app.get(2090) != 0;
            let toggle = Command::Set(2090, usize::from(!checked));
            let status = if checked { "Checked" } else { "Unchecked" };
            let [left, right] = row(centered(area, 460., area.h), 12., [Weight(1.); 2]);
            for (id, slot) in [(2090, left), (2095, right)] {
                let bounds = target(ui, slot, s, id, status);
                let item = MenuItem::new(id + 2, "Check", toggle).checked(checked);
                ui.context_menu(id, bounds, [item]);
            }
        }
        11 => {
            let [left, right] = row(centered(area, 460., area.h), 12., [Weight(1.); 2]);
            let color = ["Color", "Red", "Blue"][app.get(2100)];
            let shape = ["Shape", "Circle", "Square"][app.get(2105)];
            let left = target(ui, left, s, 2100, color);
            let right = target(ui, right, s, 2105, shape);
            let red = MenuItem::new(2102, "Red", Command::Set(2100, 1));
            let blue = MenuItem::new(2103, "Blue", Command::Set(2100, 2));
            let circle = MenuItem::new(2107, "Circle", Command::Set(2105, 1));
            let square = MenuItem::new(2108, "Square", Command::Set(2105, 2));
            ui.context_menu(2100, left, [red, blue]);
            ui.context_menu(2105, right, [circle, square]);
        }
        12 => {
            let pick = |n| Command::Set(2110, n);
            let selection = ["", "First", "Second"][app.get(2110)];
            let bounds = target(ui, area, s, 2110, selection);
            let a = MenuItem::new(2112, "Select", pick(1));
            let b = MenuItem::new(2113, "Select", pick(2));
            ui.context_menu(
                2110,
                bounds,
                [
                    MenuItem::submenu("First", [a]),
                    MenuItem::submenu("Second", [b]),
                ],
            );
        }
        13 => {
            let n = app.get(2120);
            let bounds = target(ui, area, s, 2120, format!("Count · {n}"));
            let add = Command::Set(2120, n + 1);
            let clear = Command::Set(2120, 0);
            ui.context_menu(
                2120,
                bounds,
                [
                    MenuItem::new(2122, "Add one", add),
                    MenuItem::separator(),
                    MenuItem::new(2123, "Clear count", clear)
                        .symbol("trash")
                        .destructive()
                        .enabled(n > 0),
                ],
            );
        }
        14 => {
            let n = app.get(2130);
            let bounds = target(
                ui,
                area,
                s,
                2130,
                format!("Control-click, then Esc · Count {n}"),
            );
            let add = Command::Set(2130, n + 1);
            ui.context_menu(2130, bounds, [MenuItem::new(2132, "Add one", add)]);
        }
        15 => {
            let selected = app.get(2140);
            let status = if selected == 0 {
                "Use ↑ and ↓ to navigate".into()
            } else {
                format!("{selected} of 100")
            };
            let bounds = target(ui, area, s, 2140, status);
            let items = (1..=100).map(|i| {
                let pick = Command::Set(2140, i as usize);
                MenuItem::new(2150 + i, i.to_string(), pick).radio(i as usize == selected)
            });
            ui.context_menu(2140, bounds, items);
        }
        16 => {
            let bounds = target(ui, area, s, 2260, "All items are unavailable");
            let checked = MenuItem::new(2262, "Checked", Command::Set(2260, 1));
            let mixed = MenuItem::new(2263, "Mixed", Command::Set(2260, 2));
            let selected = MenuItem::new(2264, "Selected", Command::Set(2260, 3));
            ui.context_menu(
                2260,
                bounds,
                [
                    checked.checked(true).enabled(false),
                    mixed.mixed().enabled(false),
                    selected.radio(true).enabled(false),
                ],
            );
        }
        17 => {
            let n = app.get(2270);
            let bounds = target(ui, area, s, 2270, format!("Count · {n}"));
            let add = Command::Set(2270, n + 1);
            let item = MenuItem::new(2272, "Add one", add).symbol("missing.symbol");
            ui.context_menu(2270, bounds, [item]);
        }
        18 => {
            let pick = |n| Command::Set(2280, n);
            let selection = ["", "Café", "東京", "مرحبًا"][app.get(2280)];
            let bounds = target(ui, area, s, 2280, selection);
            ui.context_menu(
                2280,
                bounds,
                [
                    MenuItem::new(2282, "Café", pick(1)),
                    MenuItem::new(2283, "東京", pick(2)),
                    MenuItem::new(2284, "مرحبًا", pick(3)),
                ],
            );
        }
        19 => {
            let [left, both, right] = row(centered(area, 456., 64.), 0., [Weight(1.); 3]);
            let a = Rect {
                w: left.w + both.w,
                ..left
            };
            let b = Rect {
                w: both.w + right.w,
                ..both
            };
            for (id, region, name, label, tint) in [
                (2290, a, "A", left, s.blue),
                (2295, b, "B", right, s.purple),
            ] {
                let count = app.get(id);
                let line = if s.increase_contrast {
                    s.text
                } else {
                    tint.opacity(0.4)
                };
                ui.quad(region, tint.opacity(0.08), 8., 1., line);
                ui.label(
                    id,
                    label,
                    format!("{name} only · {count}"),
                    s.body,
                    s.text,
                    false,
                    Align::Center,
                );
                let add = Command::Set(id, count + 1);
                let title = MenuItem::header(name);
                let item = MenuItem::new(id + 2, "Add one", add);
                ui.context_menu(id, region, [title, item]);
            }
            ui.label(2298, both, "A and B", s.body, s.text, true, Align::Center);
        }
        20 => {
            let full = centered(area, 420., 64.);
            let [visible, outside] = row(full, 0., [Fixed(280.), Weight(1.)]);
            let n = app.get(2300);
            ui.quad(full, s.control, 8., 1., s.separator);
            ui.label(
                2303,
                outside,
                "Outside clip",
                s.body,
                s.secondary,
                false,
                Align::Center,
            );
            target(ui, visible, s, 2300, format!("Count · {n}"));
            let add = Command::Set(2300, n + 1);
            let item = MenuItem::new(2302, "Add one", add);
            ui.with_clip(visible, |ui| ui.context_menu(2300, full, [item]));
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{MenuEntry, MenuRole, Runtime};
    use std::time::Duration;

    const NOW: Duration = Duration::ZERO;

    fn open(title: &str) -> Runtime<Playground> {
        let mut rt = Runtime::new(Playground::default(), crate::MINIMUM.0, crate::MINIMUM.1);
        rt.command(NOW, "menus").unwrap();
        rt.invoke(NOW, "case", Some(title)).unwrap();
        rt
    }

    fn entry(rt: &Runtime<Playground>, id: u32) -> &MenuEntry {
        rt.system_controls()
            .menu_entries()
            .iter()
            .find(|e| e.id == id)
            .unwrap()
    }

    fn choose(rt: &mut Runtime<Playground>, owner: u32, id: u32) {
        assert!(rt.activate_menu(NOW, owner, id).handled, "{owner} / {id}");
        assert_eq!(rt.take_error(), None);
    }

    #[test]
    fn actions_have_no_proxy_controls_and_disappear_when_scrolled_away() {
        let mut rt = open("Basic actions");
        for (id, value) in [(160, 1), (161, 2), (162, 3)] {
            assert!(rt.bounds(id).is_none());
            let label = rt.bounds(163).unwrap();
            assert_eq!(entry(&rt, id).bounds.intersection(label), Some(label));
            choose(&mut rt, 163, id);
            assert_eq!(rt.model().variant(Page::Menus), value);
            assert!(
                rt.elements()
                    .iter()
                    .any(|el| el.id == 164 && el.label == entry(&rt, id).label)
            );
        }
        rt.invoke(NOW, "case", Some("Disabled items")).unwrap();
        assert!(!rt.activate_menu(NOW, 163, 160).handled);
        assert!(!rt.activate_menu(NOW, 2010, 2012).handled);
        for _ in 0..5 {
            choose(&mut rt, 2010, 2013);
        }
        assert!(!rt.activate_menu(NOW, 2010, 2013).handled);
        choose(&mut rt, 2010, 2012);
        assert_eq!(rt.model().get(2010), 4);
        assert_eq!(rt.model().variant(Page::Menus), 3);
    }

    #[test]
    fn checkboxes_mixed_indicator_and_radio_items_follow_the_model() {
        let mut rt = open("Checkbox items");
        for (id, first, second) in [(2032, true, false), (2033, true, true), (2032, false, true)] {
            choose(&mut rt, 2030, id);
            assert_eq!(entry(&rt, 2032).selected, first);
            assert_eq!(entry(&rt, 2033).selected, second);
        }
        rt.invoke(NOW, "case", Some("Mixed checkmark")).unwrap();
        assert_eq!(entry(&rt, 2042).role, MenuRole::Mixed);
        choose(&mut rt, 2040, 2042);
        assert!((2042..=2044).all(|id| entry(&rt, id).selected));
        choose(&mut rt, 2040, 2042);
        assert!((2042..=2044).all(|id| !entry(&rt, id).selected));
        choose(&mut rt, 2040, 2044);
        assert_eq!(entry(&rt, 2042).role, MenuRole::Mixed);

        rt.invoke(NOW, "case", Some("Radio items")).unwrap();
        for id in [2054, 2053, 2052] {
            choose(&mut rt, 2050, id);
            for member in 2052..=2054 {
                assert_eq!(entry(&rt, member).role, MenuRole::Radio);
                assert_eq!(entry(&rt, member).selected, member == id);
            }
        }
    }

    #[test]
    fn trigger_ownership_is_distinct_from_shared_selection() {
        let mut rt = open("Shared selection across triggers");
        assert!(!rt.activate_menu(NOW, 2090, 2097).handled);
        choose(&mut rt, 2090, 2092);
        assert!(entry(&rt, 2092).selected && entry(&rt, 2097).selected);
        choose(&mut rt, 2095, 2097);
        assert!(!entry(&rt, 2092).selected && !entry(&rt, 2097).selected);

        rt.invoke(NOW, "case", Some("Different menus per trigger"))
            .unwrap();
        choose(&mut rt, 2100, 2103);
        choose(&mut rt, 2105, 2107);
        assert_eq!((rt.model().get(2100), rt.model().get(2105)), (2, 1));
        rt.invoke(NOW, "case", Some("Repeated labels")).unwrap();
        assert_eq!(entry(&rt, 2112).label, entry(&rt, 2113).label);
        for (id, value) in [(2112, 1), (2113, 2)] {
            choose(&mut rt, 2110, id);
            assert_eq!(rt.model().get(2110), value);
        }
    }

    #[test]
    fn overlap_combines_commands_in_order_and_clipping_limits_the_hit_area() {
        let mut rt = open("Overlapping regions");
        let a = entry(&rt, 2292).bounds;
        let b = entry(&rt, 2297).bounds;
        assert_eq!(a.intersection(b), rt.bounds(2298));
        assert!(a.intersection(rt.bounds(2295).unwrap()).is_none());
        assert!(b.intersection(rt.bounds(2290).unwrap()).is_none());
        let middle = rt.bounds(2298).unwrap();
        let ids: Vec<_> = rt
            .system_controls()
            .menu_entries()
            .iter()
            .filter(|e| e.enabled && e.bounds.contains(middle.x, middle.y))
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, [2292, 2297]);
        choose(&mut rt, 2295, 2297);
        assert_eq!((rt.model().get(2290), rt.model().get(2295)), (0, 1));

        rt.invoke(NOW, "case", Some("Clipped region")).unwrap();
        let clipped = entry(&rt, 2302).bounds;
        assert_eq!(
            clipped.intersection(rt.bounds(2300).unwrap()),
            rt.bounds(2300)
        );
        assert!(clipped.intersection(rt.bounds(2303).unwrap()).is_none());
        choose(&mut rt, 2300, 2302);
        assert_eq!(rt.model().get(2300), 1);
    }

    #[test]
    fn nested_branches_disabled_items_and_long_menus_dispatch_by_id() {
        let mut rt = open("Nested submenus");
        assert_eq!(entry(&rt, 2075).depth, 2);
        choose(&mut rt, 2070, 2075);
        assert_eq!(rt.model().get(2070), 4);
        rt.invoke(NOW, "case", Some("Disabled and empty submenus"))
            .unwrap();
        assert!(
            rt.system_controls()
                .menu_entries()
                .iter()
                .filter(|e| e.owner == 2080)
                .all(|e| !e.enabled)
        );
        assert!(!rt.activate_menu(NOW, 2080, 2082).handled);

        rt.invoke(NOW, "case", Some("Destructive action")).unwrap();
        assert!(entry(&rt, 2123).destructive);
        assert!(!rt.activate_menu(NOW, 2120, 2123).handled);
        choose(&mut rt, 2120, 2122);
        choose(&mut rt, 2120, 2123);
        assert_eq!(rt.model().get(2120), 0);

        rt.invoke(NOW, "case", Some("Long menu")).unwrap();
        choose(&mut rt, 2140, 2250);
        assert!(entry(&rt, 2250).selected);
        assert_eq!(rt.model().get(2140), 100);
        rt.command(NOW, "reset").unwrap();
        assert!(!rt.model().changed());
    }
}
