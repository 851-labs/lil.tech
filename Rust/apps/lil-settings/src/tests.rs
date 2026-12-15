use super::*;
use lil_ui::{Element, Input, Role, Runtime, scene};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;

fn window() -> Runtime<Settings> {
    Runtime::new(Settings::default(), 400., 500.)
}

fn key(rt: &mut Runtime<Settings>, key: Key) {
    assert!(rt.input(NOW, Event::Key(KeyPress::new(key))).handled);
}

fn element(rt: &Runtime<Settings>, id: u32) -> &Element {
    rt.elements().iter().find(|el| el.id == id).unwrap()
}

#[test]
fn search_toggle_and_escape_keep_the_same_setting_focused() {
    let mut rt = window();
    let compact = Switch::Compact.id();
    let original = element(&rt, compact).bounds;
    assert!(!element(&rt, view::RESET).enabled);
    assert!(
        !rt.input(NOW, Event::Input(Input::Activate(view::RESET)))
            .handled
    );
    key(&mut rt, Key::Tab);
    assert_eq!(rt.focused(), Some(view::SEARCH));
    assert_eq!(element(&rt, view::SEARCH).role, Role::Field);
    assert!(
        rt.input(
            NOW,
            Event::Edit {
                id: view::SEARCH,
                text: "compact".into()
            }
        )
        .handled
    );
    assert_eq!(element(&rt, view::SEARCH).label, "Search settings");
    assert!(rt.bounds(Switch::Contrast.id()).is_none());
    for id in [view::CLEAR, view::CHANGED, compact] {
        key(&mut rt, Key::Tab);
        assert_eq!(rt.focused(), Some(id));
    }
    key(&mut rt, Key::Space);
    let filtered = element(&rt, compact).bounds;
    assert!(filtered.y < original.y);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.focused(), Some(compact));
    assert!(element(&rt, compact).bounds.y > filtered.y);
    assert_eq!(element(&rt, compact).label, "Compact spacing");
    assert_eq!(element(&rt, compact).role, Role::Toggle { checked: true });
    assert!(rt.model().prefs.compact);
    assert!(element(&rt, view::RESET).enabled);
    assert!(!element(&rt, view::CLEAR).enabled);
}

#[test]
fn sorting_changes_reading_order_without_moving_focus_to_another_setting() {
    let mut rt = window();
    let sort = Switch::Alphabetical.id();
    let previous = element(&rt, sort).bounds;
    rt.input(NOW, Event::Input(Input::Tab { reverse: true }));
    assert_eq!(rt.focused(), Some(sort));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.focused(), Some(sort));
    assert!(element(&rt, sort).bounds.y < previous.y);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.focused(), Some(Theme::Ocean.id()));
}

#[test]
fn commands_accept_one_line_for_filter_and_keep_search_text_out_of_status() {
    let mut rt = window();
    let status = rt.invoke(NOW, "filter", Some("hIGh")).unwrap();
    assert!(!status.contains("hIGh"));
    assert!(status.contains("visible=[High contrast]"));
    assert!(rt.command(NOW, "filter").is_err());
    assert!(rt.invoke(NOW, "filter", Some("two\nlines")).is_err());
    assert!(rt.invoke(NOW, "toggle-sort", Some("extra")).is_err());
    assert_eq!(rt.model().search, "hIGh");
    rt.command(NOW, "toggle-contrast").unwrap();
    rt.command(NOW, "clear-filter").unwrap();
    assert!(rt.model().prefs.contrast);
    assert_eq!(rt.model().visible().len(), 5);
}

#[test]
fn every_control_repaints_in_the_new_theme_and_fits_at_minimum_size() {
    let mut rt = window();
    let ocean = rt.draw(NOW);
    rt.input(NOW, Event::Input(Input::Activate(Theme::Pine.id())));
    assert_eq!(rt.model().prefs.theme, Theme::Pine);
    let pine = rt.draw(NOW);
    let fill = |frame: &scene::Scene, bounds| {
        frame
            .commands()
            .iter()
            .find_map(|cmd| match cmd {
                scene::Command::Quad(q) if q.clip == bounds => Some(q.fill),
                _ => None,
            })
            .unwrap()
    };
    for el in rt.elements() {
        let b = el.bounds;
        assert!(b.x >= 0. && b.y >= 32. && b.right() < 400. && b.bottom() < 500.);
        assert!(!el.label.is_empty());
        if el.role != Role::Label {
            assert_ne!(fill(&ocean, b), fill(&pine, b), "{}", el.label);
        }
    }
}

#[test]
fn hover_reuses_layout_and_stops_requesting_frames_when_settled() {
    let mut rt = window();
    rt.draw(NOW);
    let views = rt.statistics().views;
    let bounds = element(&rt, Switch::Contrast.id()).bounds;
    rt.input(
        NOW,
        Event::Input(Input::Move {
            x: bounds.x + 10.,
            y: bounds.y + 10.,
            pressed: false,
        }),
    );
    assert!(rt.needs_frame());
    rt.draw(Duration::from_secs(2));
    assert!(!rt.needs_frame());
    assert_eq!(rt.statistics().views, views);
}

#[test]
fn theme_choices_have_stable_names_and_exactly_one_selection() {
    let mut rt = window();
    let check = |rt: &Runtime<Settings>, current| {
        assert_eq!(rt.model().prefs.theme, current);
        for choice in Theme::ALL {
            let el = element(rt, choice.id());
            assert_eq!(el.label, choice.name());
            assert_eq!(
                el.role,
                Role::Choice {
                    selected: choice == current
                }
            );
        }
    };
    check(&rt, Theme::Ocean);
    rt.input(NOW, Event::Input(Input::Activate(Theme::Pine.id())));
    check(&rt, Theme::Pine);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.focused(), Some(Theme::Plum.id()));
    check(&rt, Theme::Pine);
    key(&mut rt, Key::Space);
    check(&rt, Theme::Plum);
    key(&mut rt, Key::Enter);
    check(&rt, Theme::Plum);
    rt.command(NOW, "theme-ocean").unwrap();
    check(&rt, Theme::Ocean);
    assert_eq!(rt.focused(), Some(Theme::Plum.id()));
}

#[test]
fn mac_form_tracks_filtered_switches_and_scripted_theme_changes() {
    let mut rt = window();
    rt.set_system_style(Some(lil_ui::SystemStyle::default()));
    assert_eq!(
        rt.system_controls().widget(view::SEARCH),
        Some(lil_ui::Widget::Search)
    );
    let pine = Theme::Pine.id();
    assert_eq!(
        rt.system_controls().widget(pine),
        Some(lil_ui::Widget::Segment(Theme::Ocean.id()))
    );
    rt.command(NOW, "theme-pine").unwrap();
    assert_eq!(element(&rt, pine).role, Role::Choice { selected: true });
    let compact = Switch::Compact.id();
    assert!(
        rt.input(NOW, Event::Input(Input::Activate(compact)))
            .handled
    );
    rt.command(NOW, "toggle-compact").unwrap();
    assert_eq!(rt.focused(), Some(compact));
    assert_eq!(element(&rt, compact).role, Role::Toggle { checked: false });
    rt.invoke(NOW, "filter", Some("contrast")).unwrap();
    assert!(rt.system_controls().widget(compact).is_none());
    assert!(rt.system_controls().widget(pine).is_none());
    assert!(
        !rt.input(NOW, Event::Input(Input::Activate(compact)))
            .handled
    );
}

#[test]
fn general_links_sidebar_and_history_share_one_page() {
    let mut rt = Runtime::new(Settings::default(), 740., 552.);
    rt.set_system_style(Some(lil_ui::SystemStyle::default()));
    assert_eq!(rt.model().current(), Page::General);
    let click = |rt: &mut Runtime<Settings>, name: &str, role| {
        let target = rt
            .elements()
            .iter()
            .find(|e| e.label == name && e.role == role)
            .unwrap()
            .id;
        assert!(rt.input(NOW, Event::Input(Input::Activate(target))).handled);
    };
    click(&mut rt, "Appearance", Role::Button);
    assert_eq!(rt.model().current(), Page::Appearance);
    click(&mut rt, "Pine", Role::Choice { selected: false });
    rt.command(NOW, "back").unwrap();
    assert_eq!(rt.model().current(), Page::General);
    rt.command(NOW, "forward").unwrap();
    assert_eq!(rt.model().current(), Page::Appearance);
    rt.command(NOW, "back").unwrap();
    click(
        &mut rt,
        "Changed Settings",
        Role::Choice { selected: false },
    );
    assert_eq!(rt.model().visible(), vec![crate::model::Item::Theme]);
    assert!(rt.command(NOW, "forward").is_err());
    rt.command(NOW, "reset-defaults").unwrap();
    assert_eq!(rt.model().prefs.theme, Theme::Ocean);
}

#[test]
fn searching_across_sections_preserves_the_editor_across_resize() {
    let mut rt = Runtime::new(Settings::default(), 620., 500.);
    rt.set_system_style(Some(lil_ui::SystemStyle::default()));
    rt.command(NOW, "layout").unwrap();
    rt.command(NOW, "find").unwrap();
    rt.invoke(NOW, "filter", Some("contrast")).unwrap();
    for width in [620., 400., 740.] {
        rt.input(
            NOW,
            Event::Resize {
                width,
                height: 500.,
            },
        );
        assert_eq!(rt.focused(), Some(view::SEARCH));
        assert_eq!(rt.field_value(view::SEARCH), Some("contrast"));
        assert!(rt.bounds(Switch::Contrast.id()).is_some());
        assert!(rt.bounds(Switch::Compact.id()).is_none());
    }
    key(&mut rt, Key::Escape);
    assert_eq!(rt.model().current(), Page::Layout);
    assert!(rt.bounds(Switch::Compact.id()).is_some());
}
