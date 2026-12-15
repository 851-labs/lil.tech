use super::*;
use lil_ui::{DrawOptions, Input, Rect, Role, Runtime, SystemStyle, Widget};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;

fn catalog() -> Runtime<Playground> {
    let mut rt = Runtime::new(Playground::default(), DEFAULT.0, DEFAULT.1);
    rt.set_system_style(Some(SystemStyle {
        body: 13.,
        caption: 11.,
        ..Default::default()
    }));
    rt
}

fn activate(rt: &mut Runtime<Playground>, id: u32) {
    assert!(
        rt.input(NOW, Event::Input(Input::Activate(id))).handled,
        "{id}"
    );
}

fn key(rt: &mut Runtime<Playground>, key: Key) {
    assert!(rt.input(NOW, Event::Key(KeyPress::new(key))).handled);
}

#[test]
fn every_page_fits_at_the_minimum_size_and_across_resizes() {
    let mut rt = catalog();
    for (width, height) in [MINIMUM, DEFAULT, (780., 720.), (1200., 570.), (1600., 940.)] {
        rt.input(NOW, Event::Resize { width, height });
        for page in Page::ALL {
            rt.command(NOW, page.action().id).unwrap();
            assert_eq!(rt.model().page, page);
            assert_eq!(rt.system_controls().widget(FIND), Some(Widget::Search));
            let cases = pages::cases(page);
            assert!(cases.len() >= 2);
            assert!(
                rt.bounds(7).is_none(),
                "unexpected sidebar count on {page:?}"
            );
            // Browsing uses natural scrolling and the sidebar. The header
            // contains only the page title and description at every size.
            for element in rt.elements() {
                if element.bounds.x >= view::viewport(Rect::new(0., 0., width, height)).x
                    && element.bounds.y < rt.model().sections.viewport.y
                {
                    assert!(matches!(element.id, 4 | 5), "{page:?} {element:?}");
                }
            }
            for (index, case) in cases.iter().enumerate() {
                let name = case.title;
                rt.invoke(NOW, "case", Some(name)).unwrap();
                assert_eq!(rt.model().sections.index, index, "{page:?} {name}");
                assert!(
                    (1..=10).contains(&case.code.lines().count()),
                    "{page:?} {name}"
                );
                let base = 9000 + index as u32 * 10;
                assert_eq!(rt.bounds(base).unwrap().h, 24.);
                assert_eq!(rt.bounds(base + 8).unwrap().h, 24.);
                assert!(!case.hint.is_empty(), "missing hint for {page:?} {name}");
                assert_eq!(rt.bounds(base + 1).unwrap().h, 20.);
                // A neighboring heading may just enter the viewport. Its
                // Copy button should appear in the same strip as its title.
                for other in 0..cases.len() {
                    let heading = 9000 + other as u32 * 10;
                    let line = |id| rt.bounds(id).map(|r| (r.y, r.h));
                    assert_eq!(line(heading), line(heading + 8), "{page:?} {name}");
                }
                for (i, el) in rt.elements().iter().enumerate() {
                    let r = el.bounds;
                    if [DEFAULT, MINIMUM].contains(&(width, height))
                        && (40..9000).contains(&el.id)
                        && el.role != Role::Label
                    {
                        let viewport = rt.model().sections.viewport;
                        assert!(
                            r.y > viewport.y && r.bottom() < viewport.bottom(),
                            "{page:?} {name} cuts a control at {width} × {height}: {el:?}"
                        );
                    }
                    assert!(r.intersection(Rect::new(0., 0., 84., 44.)).is_none());
                    for other in &rt.elements()[..i] {
                        assert!(
                            r.intersection(other.bounds).is_none(),
                            "{page:?} {name}: {el:?} overlaps {other:?}"
                        );
                    }
                }
                for (i, line) in case.code.lines().enumerate() {
                    assert!(line.chars().count() <= 55, "{page:?} {name}: {line}");
                    let code = rt
                        .elements()
                        .iter()
                        .find(|el| el.id == 20_000 + 128 * index as u32 + i as u32)
                        .unwrap();
                    assert_eq!(code.label, line);
                    assert!(
                        code.bounds.w >= 450. && code.bounds.h == 18.,
                        "{page:?} {name}"
                    );
                }
                rt.draw_hosted(NOW, DrawOptions::default());
                assert!(!rt.needs_frame());
            }
        }
    }
}

#[test]
fn sidebar_and_script_commands_share_state_and_reset_only_one_example() {
    let mut rt = catalog();
    for page in Page::ALL {
        activate(&mut rt, page.id());
        assert_eq!(rt.model().page, page);
        assert_eq!(rt.model().variant(page), page.initial());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.id == page.id() && e.role == Role::Choice { selected: true })
        );
        if let Some(max) = page.maximum() {
            rt.invoke(NOW, "set-value", Some(&max.to_string())).unwrap();
            assert_eq!(rt.model().variant(page), max);
            let status = rt.model().status();
            for bad in ["", "-1", "3.5", &((max + 1).to_string())] {
                assert!(rt.invoke(NOW, "set-value", Some(bad)).is_err());
                assert_eq!(rt.model().status(), status);
            }
        }
    }
    rt.command(NOW, "buttons").unwrap();
    assert_eq!(rt.model().variant(Page::Buttons), 3);
    rt.command(NOW, "reset").unwrap();
    assert!(!rt.model().changed());
    assert_eq!(rt.model().variant(Page::Switches), 7);
    rt.set_system_style(None);
    assert!(rt.system_controls().widget(FIND).is_none());
    activate(&mut rt, 101);
    assert_eq!(rt.model().variant(Page::Buttons), 2);
}

#[test]
fn filter_keeps_focus_through_page_and_window_changes_and_rejects_stale_input() {
    let mut rt = catalog();
    rt.command(NOW, "find").unwrap();
    let filter = |rt: &mut Runtime<Playground>, query: &str| {
        assert!(
            rt.input(
                NOW,
                Event::Edit {
                    id: FIND,
                    text: query.into()
                }
            )
            .handled
        );
        assert_eq!(rt.focused(), Some(FIND));
    };
    filter(&mut rt, "text input");
    assert_eq!(rt.model().visible().count(), 3);
    assert_eq!(rt.model().page, Page::Fields);
    key(&mut rt, Key::Down);
    assert_eq!(rt.model().page, Page::Search);
    key(&mut rt, Key::Down);
    assert_eq!(rt.model().page, Page::Editor);
    assert!(rt.native_editors().document.is_some());
    rt.input(
        NOW,
        Event::Resize {
            width: MINIMUM.0,
            height: MINIMUM.1,
        },
    );
    assert_eq!(rt.focused(), Some(FIND));
    assert_eq!(rt.field_value(FIND), Some("text input"));
    filter(&mut rt, "no component matches this private query");
    assert!(rt.native_editors().document.is_none());
    assert!(!rt.inspect().contains("private query"));
    assert!(!rt.model().status().contains("private query"));
    assert!(
        !rt.input(NOW, Event::Input(Input::Activate(Page::Editor.id())))
            .handled
    );
    assert!(rt.command(NOW, "next").is_err());
    activate(&mut rt, 3);
    assert_eq!(rt.focused(), Some(FIND));
    filter(&mut rt, "  EDITor ");
    assert!(rt.input(NOW, Event::Submit(FIND)).handled);
    assert_eq!(rt.focused(), Some(text::EDITOR));
    assert!(rt.model().query.is_empty());
}

#[test]
fn sidebar_finds_components_by_control_name_or_rust_api() {
    let mut app = Playground::default();
    for (query, page) in [
        ("NSButton", Page::Buttons),
        ("ui.system_switch()", Page::Switches),
        ("NSSegmentedControl", Page::Segments),
        ("Ui::context_item_for", Page::Menus),
        ("Ui::custom", Page::Custom),
        ("ui.field_styled", Page::Fields),
        ("NSSearchField", Page::Search),
        ("Ui::editor_versioned", Page::Editor),
        ("SymbolWeight", Page::Symbols),
        ("ui.system_style()", Page::Colors),
        ("ui.monospace", Page::Typography),
        ("Decoration::Glass", Page::Glass),
        ("unified_titlebar()", Page::Window),
    ] {
        app.filter(query).unwrap();
        assert_eq!(app.visible().collect::<Vec<_>>(), [page], "{query}");
        assert_eq!(app.page, page);
    }
}

#[test]
fn search_arrows_and_return_select_a_visible_place() {
    let mut rt = catalog();
    rt.command(NOW, "search").unwrap();
    rt.invoke(NOW, "type", Some("San Francisco")).unwrap();
    key(&mut rt, Key::Down);
    assert_eq!(rt.model().variant(Page::Search), 2);
    key(&mut rt, Key::Up);
    assert_eq!(rt.model().variant(Page::Search), 0);
    rt.invoke(NOW, "type", Some("Seattle")).unwrap();
    assert!(rt.input(NOW, Event::Submit(text::SEARCH)).handled);
    assert_eq!(rt.model().variant(Page::Search), 3);
    assert_eq!(rt.focused(), Some(304));
}

#[test]
fn custom_buttons_and_window_preview_are_live() {
    let mut rt = catalog();
    rt.command(NOW, "custom").unwrap();
    activate(&mut rt, 73);
    assert_eq!(rt.model().variant(Page::Custom), 3);
    key(&mut rt, Key::Space);
    assert_eq!(rt.model().variant(Page::Custom), 0);
    rt.command(NOW, "window").unwrap();
    let unified = rt.bounds(82).unwrap();
    activate(&mut rt, 80);
    assert!(rt.bounds(82).unwrap().y > unified.y);
    rt.invoke(NOW, "case", Some("Appearance and accessibility settings"))
        .unwrap();
    rt.set_reduced_motion(true);
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.id == 90 && el.label == "On")
    );
}

#[test]
fn section_navigation_shares_scroll_position_and_filters_jump_to_matching_cases() {
    let mut rt = catalog();
    rt.command(NOW, "menus").unwrap();
    let title = rt.bounds(4).unwrap();
    let first = rt.bounds(9000).unwrap();
    assert!(rt.command(NOW, "previous-case").is_err());
    key(&mut rt, Key::PageDown);
    assert_eq!(rt.model().sections.index, 1);
    assert_eq!(rt.bounds(9010), Some(first));
    rt.command(NOW, "next-case").unwrap();
    assert_eq!(rt.model().sections.index, 2);
    rt.command(NOW, "previous-case").unwrap();
    assert_eq!(rt.model().sections.index, 1);
    key(&mut rt, Key::PageUp);
    assert_eq!(rt.model().sections.index, 0);
    let wheel = |rt: &mut Runtime<Playground>, x, delta| {
        rt.input(NOW, Event::Scroll { x, y: 200., delta });
    };
    wheel(&mut rt, 120., 50.);
    assert_eq!(rt.bounds(9000), Some(first));
    wheel(&mut rt, 500., 120.);
    assert!(rt.bounds(9000).is_none());
    assert_eq!(rt.bounds(4), Some(title));
    let thumb = rt.model().sections.thumb(Page::Menus).unwrap();
    for event in [
        Input::Press {
            x: thumb.x,
            y: thumb.y + 2.,
        },
        Input::Move {
            x: thumb.x,
            y: DEFAULT.1,
            pressed: true,
        },
        Input::Release {
            x: thumb.x,
            y: DEFAULT.1,
        },
    ] {
        assert!(rt.input(NOW, Event::Input(event)).handled);
    }
    assert_eq!(
        rt.model().sections.index + 1,
        pages::cases(Page::Menus).len()
    );
    assert!(rt.command(NOW, "next-case").is_err());
    assert!(rt.invoke(NOW, "case", Some("0")).is_err());
    assert!(rt.invoke(NOW, "case", Some("999")).is_err());
    rt.invoke(NOW, "filter", Some("Toggle with a custom indicator"))
        .unwrap();
    assert_eq!(rt.model().page, Page::Custom);
    assert_eq!(rt.model().sections.index, 2);
    assert_eq!(rt.focused(), Some(FIND));
    assert!(rt.input(NOW, Event::Submit(FIND)).handled);
    assert!(rt.bounds(77).is_some());
    activate(&mut rt, 77);
    assert_eq!(rt.model().get(77), 1);
    rt.command(NOW, "reset").unwrap();
    assert!(!rt.model().changed());
}

#[test]
fn navigating_between_examples_targets_the_current_editable_field() {
    let mut rt = catalog();
    rt.command(NOW, "fields").unwrap();
    assert!(rt.system_controls().menu_entries().is_empty());
    rt.invoke(NOW, "case", Some("2")).unwrap();
    assert_eq!(rt.model().sections.index, 1);
    assert_eq!(rt.focused(), Some(text::STYLED));
    let secret = "Private secondary field";
    rt.invoke(NOW, "type", Some(secret)).unwrap();
    assert_eq!(rt.model().field, TITLE);
    assert_eq!(rt.model().styled, secret);
    assert!(!rt.inspect().contains(secret));
    rt.command(NOW, "editor").unwrap();
    assert_eq!(rt.focused(), Some(text::EDITOR));
    rt.invoke(NOW, "case", Some("2")).unwrap();
    assert_eq!(rt.focused(), Some(text::PLAIN));
    rt.invoke(NOW, "type", Some("A\nB")).unwrap();
    assert_eq!(rt.model().plain_revision, 1);
    assert_eq!(rt.model().revision, 0);
    assert_eq!(rt.model().input(text::PLAIN), "A\nB");
    rt.command(NOW, "reset").unwrap();
    assert_eq!(rt.model().plain_revision, 2);
    assert_eq!(rt.focused(), Some(text::EDITOR));
    assert!(!rt.model().changed());
}

#[test]
fn copy_exports_only_the_chosen_rust_fragment_once_then_returns_to_idle() {
    let mut rt = catalog();
    rt.command(NOW, "fields").unwrap();
    let secret = "Private typed text";
    rt.invoke(NOW, "type", Some(secret)).unwrap();
    assert!(rt.take_clipboard_text().is_none());
    activate(&mut rt, 9018);
    let source = rt.take_clipboard_text().unwrap();
    assert_eq!(source, pages::cases(Page::Fields)[1].code);
    assert!(!source.contains(secret));
    assert!(rt.take_clipboard_text().is_none());
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.id == 9018 && el.label == "Copied")
    );
    rt.draw(Duration::from_secs(2));
    assert!(!rt.needs_frame());
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.id == 9018 && el.label == "Copy code")
    );
}
