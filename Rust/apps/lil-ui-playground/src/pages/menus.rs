//! Native context menus with one working example per menu pattern.
use super::*;
use lil_ui::MenuItem;

pub(super) fn cases(_page: Page) -> &'static [Case] {
    CASES
}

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
    )
    .hint("Press Esc to close the menu without changing the selected color."),
    Case::new(
        "SF Symbols",
        64.,
        r#"let pick = |n| Command::Set(2000, n);
let circle = MenuItem::new(2002, "Circle", pick(1));
let star = MenuItem::new(2003, "Star", pick(2));
ui.context_menu(2000, bounds, [
    circle.symbol("circle"), star.symbol("star"),
]);"#,
    )
    .hint("Choose a shape to see its menu icon next to the selection."),
    Case::new(
        "Disabled items",
        64.,
        r#"let flags = app.get(2010);
let toggle = |bit| Command::Set(2010, flags ^ bit);
let locked = flags & 1 == 0;
let lock = MenuItem::new(2013, "Lock", toggle(1))
    .checked(locked);
let star = MenuItem::new(2012, "Show star", toggle(2))
    .checked(flags & 2 == 0).enabled(!locked);
ui.context_menu(2010, bounds, [lock, star]);"#,
    )
    .hint("Uncheck Lock to enable Show star."),
    Case::new(
        "Group labels and separators",
        64.,
        r#"let pick = |n| Command::Set(2020, n);
ui.context_menu(2020, bounds, [
    MenuItem::header("Favorites"),
    MenuItem::new(2022, "日本語", pick(1)),
    MenuItem::separator(),
    MenuItem::header("All languages"),
    MenuItem::new(2023, "English", pick(2)),
    MenuItem::new(2024, "日本語", pick(3)),
]);"#,
    )
    .hint("Choose 日本語 in each group to see which command ran."),
    Case::new(
        "Checkbox items",
        64.,
        r#"let flags = app.get(2030);
let toggle = |bit| Command::Set(2030, flags ^ bit);
let bold = MenuItem::new(2032, "Bold", toggle(1))
    .checked(flags & 1 != 0);
let italic = MenuItem::new(2033, "Italic", toggle(2))
    .checked(flags & 2 != 0);
ui.context_menu(2030, bounds, [bold, italic]);"#,
    )
    .hint("Turn on Bold and Italic together, then turn just one off."),
    Case::new(
        "Mixed checkmark",
        64.,
        r#"let n = app.get(2040) ^ 1; // Red starts checked.
let row = |id, s, next| MenuItem::new(
    id, s, Command::Set(2040, next ^ 1));
let red = row(2043, "Red", n ^ 1).checked(n & 1 > 0);
let blue = row(2044, "Blue", n ^ 2).checked(n & 2 > 0);
let next = if n == 3 { 0 } else { 3 };
let all = row(2042, "All", next);
let all = if n.count_ones() == 1 { all.mixed() }
    else { all.checked(n == 3) };
ui.context_menu(2040, bounds, [all, red, blue]);"#,
    )
    .hint("A dash beside All means only one color is selected."),
    Case::new(
        "Radio items",
        64.,
        r#"let selected = app.get(2050);
let pick = |n| Command::Set(2050, n);
let sizes = ["Small", "Medium", "Large"];
let items = sizes.into_iter().enumerate();
let rows = items.map(|(i, label)| {
    MenuItem::new(2052 + i as u32, label, pick(i))
        .radio(i == selected)
});
ui.context_menu(2050, bounds, rows);"#,
    )
    .hint("Choosing a new text size clears the previous selection."),
    Case::new(
        "Different menus per trigger",
        64.,
        r#"let color = |i| Command::Set(2100, i);
let shape = |i| Command::Set(2105, i);
let red = MenuItem::new(2102, "Red", color(1));
let blue = MenuItem::new(2103, "Blue", color(2));
let circle = MenuItem::new(2107, "Circle", shape(1));
let square = MenuItem::new(2108, "Square", shape(2));
ui.context_menu(2100, left, [red, blue]);
ui.context_menu(2105, right, [circle, square]);"#,
    )
    .hint("Set the color on the left and the shape on the right."),
    Case::new(
        "Nested submenus",
        64.,
        r#"let pick = |i| Command::Set(2070, i);
let red = MenuItem::new(2072, "Red", pick(1));
let orange = MenuItem::new(2073, "Orange", pick(2));
let blue = MenuItem::new(2074, "Blue", pick(3));
let green = MenuItem::new(2075, "Green", pick(4));
let color = MenuItem::submenu("Color", [
    MenuItem::submenu("Warm", [red, orange]),
    MenuItem::submenu("Cool", [blue, green]),
]);
ui.context_menu(2070, bounds, [color]);"#,
    )
    .hint("Open Color and choose a shade from Warm or Cool."),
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
    )
    .hint("Choose Add one to enable Clear count."),
    Case::new(
        "Long menu",
        64.,
        r#"let selected = app.get(2140);
let items = (1..=100).map(|i| {
    let pick = Command::Set(2140, i as usize);
    MenuItem::new(2150 + i, format!("{i}%"), pick)
        .radio(i as usize == selected)
});
ui.context_menu(2140, bounds, items);"#,
    )
    .hint("Use the arrow keys to choose an opacity from 1% to 100%."),
];

fn marker(ui: &mut Ui<Command>, bounds: Rect, icon: &'static str, color: Color) {
    let rect = Rect::new(bounds.x + 20., bounds.y + (bounds.h - 18.) / 2., 18., 18.);
    ui.symbol(Symbol::new(icon), rect, color);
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
            let i = app.variant(Page::Menus);
            let selected = ["", "Red", "Green", "Blue"][i];
            let bounds = target(ui, area, s, 163, selected);
            if i != 0 {
                marker(ui, bounds, "circle.fill", [s.red, s.green, s.blue][i - 1]);
            }
            let pick = |n| Command::Select(Page::Menus, n);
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
            let i = app.get(2000);
            let bounds = target(ui, area, s, 2000, ["", "Circle", "Star"][i]);
            if i != 0 {
                marker(ui, bounds, ["circle", "star"][i - 1], s.text);
            }
            let pick = |n| Command::Set(2000, n);
            let circle = MenuItem::new(2002, "Circle", pick(1));
            let star = MenuItem::new(2003, "Star", pick(2));
            ui.context_menu(2000, bounds, [circle.symbol("circle"), star.symbol("star")]);
        }
        2 => {
            let flags = app.get(2010);
            let status = [
                "Locked · Star shown",
                "Unlocked · Star shown",
                "Locked · Star hidden",
                "Unlocked · Star hidden",
            ][flags];
            let bounds = target(ui, area, s, 2010, status);
            if flags & 2 == 0 {
                marker(ui, bounds, "star.fill", s.orange);
            }
            let toggle = |bit| Command::Set(2010, flags ^ bit);
            let locked = flags & 1 == 0;
            let lock = MenuItem::new(2013, "Lock", toggle(1)).checked(locked);
            let star = MenuItem::new(2012, "Show star", toggle(2))
                .checked(flags & 2 == 0)
                .enabled(!locked);
            ui.context_menu(2010, bounds, [lock, star]);
        }
        3 => {
            let selection = [
                "",
                "Favorites · 日本語",
                "All languages · English",
                "All languages · 日本語",
            ][app.get(2020)];
            let bounds = target(ui, area, s, 2020, selection);
            let pick = |n| Command::Set(2020, n);
            ui.context_menu(
                2020,
                bounds,
                [
                    MenuItem::header("Favorites"),
                    MenuItem::new(2022, "日本語", pick(1)),
                    MenuItem::separator(),
                    MenuItem::header("All languages"),
                    MenuItem::new(2023, "English", pick(2)),
                    MenuItem::new(2024, "日本語", pick(3)),
                ],
            );
        }
        4 => {
            let flags = app.get(2030);
            let selected = ["Plain text", "Bold", "Italic", "Bold and italic"][flags];
            let bounds = target(ui, area, s, 2030, selected);
            let toggle = |bit| Command::Set(2030, flags ^ bit);
            let bold = MenuItem::new(2032, "Bold", toggle(1)).checked(flags & 1 != 0);
            let italic = MenuItem::new(2033, "Italic", toggle(2)).checked(flags & 2 != 0);
            ui.context_menu(2030, bounds, [bold, italic]);
        }
        5 => {
            let n = app.get(2040) ^ 1; // Red starts checked.
            let selected = ["No colors", "Red", "Blue", "Red and blue"][n];
            let bounds = target(ui, area, s, 2040, selected);
            if n & 1 != 0 {
                marker(ui, bounds, "circle.fill", s.red);
            }
            if n & 2 != 0 {
                let dx = if n == 3 { 18. } else { 0. };
                marker(ui, bounds.translated(dx, 0.), "circle.fill", s.blue);
            }
            let row = |id, s, next| MenuItem::new(id, s, Command::Set(2040, next ^ 1));
            let red = row(2043, "Red", n ^ 1).checked(n & 1 > 0);
            let blue = row(2044, "Blue", n ^ 2).checked(n & 2 > 0);
            let next = if n == 3 { 0 } else { 3 };
            let all = row(2042, "All", next);
            let all = if n.count_ones() == 1 {
                all.mixed()
            } else {
                all.checked(n == 3)
            };
            ui.context_menu(2040, bounds, [all, red, blue]);
        }
        6 => {
            let selected = app.get(2050);
            let sizes = ["Small", "Medium", "Large"];
            let style = SystemStyle {
                body: [12., 15., 18.][selected],
                ..s
            };
            let bounds = target(ui, area, style, 2050, sizes[selected]);
            let pick = |n| Command::Set(2050, n);
            let items = sizes.into_iter().enumerate();
            let rows = items.map(|(i, label)| {
                MenuItem::new(2052 + i as u32, label, pick(i)).radio(i == selected)
            });
            ui.context_menu(2050, bounds, rows);
        }
        7 => {
            let [left, right] = row(centered(area, 460., area.h), 12., [Weight(1.); 2]);
            let c = app.get(2100);
            let i = app.get(2105);
            let left = target(ui, left, s, 2100, ["Color", "Red", "Blue"][c]);
            let right = target(ui, right, s, 2105, ["Shape", "Circle", "Square"][i]);
            if c != 0 {
                marker(ui, left, "circle.fill", [s.red, s.blue][c - 1]);
            }
            if i != 0 {
                marker(ui, right, ["circle", "square"][i - 1], s.text);
            }
            let color = |i| Command::Set(2100, i);
            let shape = |i| Command::Set(2105, i);
            let red = MenuItem::new(2102, "Red", color(1));
            let blue = MenuItem::new(2103, "Blue", color(2));
            let circle = MenuItem::new(2107, "Circle", shape(1));
            let square = MenuItem::new(2108, "Square", shape(2));
            ui.context_menu(2100, left, [red, blue]);
            ui.context_menu(2105, right, [circle, square]);
        }
        8 => {
            let i = app.get(2070);
            let selected = [
                "",
                "Warm · Red",
                "Warm · Orange",
                "Cool · Blue",
                "Cool · Green",
            ][i];
            let bounds = target(ui, area, s, 2070, selected);
            if i != 0 {
                marker(
                    ui,
                    bounds,
                    "circle.fill",
                    [s.red, s.orange, s.blue, s.green][i - 1],
                );
            }
            let pick = |i| Command::Set(2070, i);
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
            let n = app.get(2120);
            let bounds = target(ui, area, s, 2120, format!("Count · {n}"));
            let set = |v| Command::Set(2120, v);
            let add = MenuItem::new(2122, "Add one", set(n + 1));
            let clear = MenuItem::new(2123, "Clear count", set(0))
                .symbol("trash")
                .destructive()
                .enabled(n > 0);
            let items = [add, MenuItem::separator(), clear];
            ui.context_menu(2120, bounds, items);
        }
        10 => {
            let selected = app.get(2140);
            let status = if selected == 0 {
                "Choose an opacity".into()
            } else {
                format!("Opacity · {selected}%")
            };
            let bounds = target(ui, area, s, 2140, status);
            if selected > 0 {
                marker(
                    ui,
                    bounds,
                    "circle.fill",
                    s.blue.opacity(selected as f32 / 100.),
                );
            }
            let items = (1..=100).map(|i| {
                let pick = Command::Set(2140, i as usize);
                MenuItem::new(2150 + i, format!("{i}%"), pick).radio(i as usize == selected)
            });
            ui.context_menu(2140, bounds, items);
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{App, MenuEntry, MenuRole, Runtime};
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
        rt.invoke(NOW, "case", Some("SF Symbols")).unwrap();
        assert!(!rt.activate_menu(NOW, 163, 160).handled);
        assert_eq!(entry(&rt, 2003).symbol, Some("star"));
        choose(&mut rt, 2000, 2003);
        assert_eq!(rt.model().get(2000), 2);
        assert_eq!(rt.model().variant(Page::Menus), 3);
    }

    #[test]
    fn locking_preserves_the_checked_or_unchecked_state() {
        let mut rt = open("Disabled items");
        assert!(entry(&rt, 2012).selected);
        assert!(!rt.activate_menu(NOW, 2010, 2012).handled);
        choose(&mut rt, 2010, 2013);
        assert!(entry(&rt, 2012).enabled);
        choose(&mut rt, 2010, 2012);
        choose(&mut rt, 2010, 2013);
        assert!(!entry(&rt, 2012).selected);
        assert!(!rt.activate_menu(NOW, 2010, 2012).handled);
    }

    #[test]
    fn repeated_labels_in_separate_groups_dispatch_distinct_actions() {
        let mut rt = open("Group labels and separators");
        let roles: Vec<_> = rt
            .system_controls()
            .menu_entries()
            .iter()
            .filter(|e| e.owner == 2020)
            .map(|e| e.role)
            .collect();
        use MenuRole::{Action, Header, Separator};
        assert_eq!(roles, [Header, Action, Separator, Header, Action, Action]);
        assert_eq!(entry(&rt, 2022).label, entry(&rt, 2024).label);
        for (id, value) in [(2022, 1), (2024, 3)] {
            choose(&mut rt, 2020, id);
            assert_eq!(rt.model().get(2020), value);
        }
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
    fn separate_targets_and_nested_commands_keep_their_owners() {
        let mut rt = open("Different menus per trigger");
        assert!(!rt.activate_menu(NOW, 2100, 2107).handled);
        choose(&mut rt, 2100, 2103);
        choose(&mut rt, 2105, 2107);
        assert_eq!((rt.model().get(2100), rt.model().get(2105)), (2, 1));
        rt.invoke(NOW, "case", Some("Nested submenus")).unwrap();
        assert!(!rt.activate_menu(NOW, 2100, 2102).handled);
        assert_eq!(entry(&rt, 2073).depth, 2);
        choose(&mut rt, 2070, 2073);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.id == 2071 && e.label == "Warm · Orange")
        );
    }

    #[test]
    fn destructive_action_and_long_menu_are_reusable_without_a_reset() {
        let mut rt = open("Destructive action");
        assert!(entry(&rt, 2123).destructive);
        assert!(!rt.activate_menu(NOW, 2120, 2123).handled);
        choose(&mut rt, 2120, 2122);
        choose(&mut rt, 2120, 2123);
        assert_eq!(rt.model().get(2120), 0);
        assert!(!entry(&rt, 2123).enabled);
        choose(&mut rt, 2120, 2122);
        assert!(entry(&rt, 2123).enabled);
        rt.invoke(NOW, "case", Some("Long menu")).unwrap();
        for (id, value) in [(2250, 100), (2151, 1)] {
            choose(&mut rt, 2140, id);
            assert!(entry(&rt, id).selected);
            assert_eq!(rt.model().get(2140), value);
        }
    }

    #[test]
    fn overlapping_targets_share_state_only_inside_their_clip() {
        #[derive(Default)]
        struct Regions(bool);
        impl App for Regions {
            type Action = bool;
            fn view(&self, ui: &mut Ui<bool>) {
                ui.with_clip(Rect::new(10., 0., 80., 60.), |ui| {
                    for (owner, x) in [(1, 0.), (2, 40.)] {
                        let item = MenuItem::new(owner + 10, "Check", !self.0).checked(self.0);
                        ui.context_menu(owner, Rect::new(x, 0., 60., 60.), [item]);
                    }
                });
            }
            fn update(&mut self, value: bool) -> Result<(), String> {
                self.0 = value;
                Ok(())
            }
        }
        let mut rt = Runtime::new(Regions::default(), 100., 60.);
        let hits = |x| {
            rt.system_controls()
                .menu_entries()
                .iter()
                .filter(|e| e.bounds.contains(x, 30.))
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        assert!(hits(9.).is_empty());
        assert_eq!(hits(10.), [11]);
        assert_eq!(hits(40.), [11, 12]);
        assert_eq!(hits(60.), [12]);
        assert!(hits(90.).is_empty());
        assert!(!rt.activate_menu(NOW, 1, 12).handled);
        assert!(rt.activate_menu(NOW, 2, 12).handled);
        assert!(
            rt.system_controls()
                .menu_entries()
                .iter()
                .all(|e| e.selected)
        );
    }
}
