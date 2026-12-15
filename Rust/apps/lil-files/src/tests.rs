use super::*;
use lil_ui::{Rect, Role, Runtime, scene};

const NOW: Duration = Duration::ZERO;

fn runtime() -> Runtime<Browser> {
    Runtime::new(Browser::new(None).unwrap(), 960., 628.)
}

#[test]
fn filters_sort_and_rows_expose_independent_single_selections() {
    let mut rt = runtime();
    let selected = |rt: &Runtime<Browser>| {
        rt.elements()
            .iter()
            .filter(|e| matches!(e.role, Role::Choice { selected: true }))
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(&rt), [7, 11, FIRST_ID]);
    for id in [8, 12, FIRST_ID + 1] {
        rt.input(NOW, Event::Input(Input::Activate(id)));
    }
    rt.command(NOW, "pin").unwrap();
    assert_eq!(selected(&rt), [8, 12, FIRST_ID + 1]);
    let element = |id| rt.elements().iter().find(|e| e.id == id).unwrap();
    assert_eq!(element(FIRST_ID).role, Role::Choice { selected: false });
    assert_eq!(element((FIRST_ID + 1) | (1 << 31)).role, Role::Button);
    assert!(!element(2).enabled);
}

fn background(rt: &mut Runtime<Browser>, at: Duration, id: u32) -> scene::Quad {
    let bounds = rt.bounds(id).unwrap();
    rt.draw(at)
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            scene::Command::Quad(q) if q.clip == bounds && q.icon.is_none() => Some(*q),
            _ => None,
        })
        .expect("control background matches its visible target")
}

#[test]
fn focus_hover_and_press_repaint_without_rebuilding_the_browser() {
    let mut rt = runtime();
    let views = rt.statistics().views;
    let idle = background(&mut rt, NOW, 7);
    let (x, y) = (idle.bounds.x + 10., idle.bounds.y + 10.);
    rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
    let focused = background(&mut rt, NOW, 7);
    assert!(focused.border > idle.border && focused.stroke != focused.fill);
    rt.input(
        NOW,
        Event::Input(Input::Move {
            x,
            y,
            pressed: false,
        }),
    );
    let later = Duration::from_millis(500);
    assert!(background(&mut rt, later, 7).fill.r > idle.fill.r);
    rt.input(later, Event::Input(Input::Press { x, y }));
    assert!(background(&mut rt, later * 2, 7).fill.r < idle.fill.r);
    assert_eq!(rt.statistics().views, views);
}

#[test]
fn scrolling_clips_the_row_and_its_focus_ring_together() {
    let mut rt = runtime();
    rt.command(NOW, "first").unwrap();
    let r = rt.bounds(FIRST_ID).unwrap();
    rt.input(
        NOW,
        Event::Scroll {
            x: r.x + 10.,
            y: r.y + 10.,
            delta: 13.,
        },
    );
    let row = background(&mut rt, NOW, FIRST_ID);
    assert!(row.border > 0.);
    assert_eq!(row.bounds.h, ROW);
    assert_eq!(row.clip.y, r.y);
    assert_eq!(row.clip.h, ROW - 13.);
}

#[test]
fn pointer_keyboard_and_scripted_navigation_use_the_same_selection() {
    let mut rt = runtime();
    let region = rt.bounds(FIRST_ID + 1).unwrap();
    let (x, y) = (region.x + 10., region.y + 10.);
    for event in [Input::Press { x, y }, Input::Release { x, y }] {
        assert!(rt.input(NOW, Event::Input(event)).handled);
    }
    rt.input(NOW, Event::Key(KeyPress::new(Key::Down)));
    assert_eq!(rt.focused(), Some(FIRST_ID + 2));
    assert_eq!(rt.focused(), rt.model().folder.selected);
    rt.input(NOW, Event::Key(KeyPress::new(Key::Enter)));
    assert_eq!(rt.model().folder.title, "Photography");
    rt.command(NOW, "back").unwrap();
    assert_eq!(rt.model().folder.active(), Some(FIRST_ID + 2));
    for delta in [10_000., -10_000.] {
        rt.input(NOW, Event::Scroll { x, y, delta });
        assert_eq!(rt.model().folder.active(), Some(FIRST_ID + 2));
        assert_eq!(rt.bounds(FIRST_ID + 2).is_none(), delta > 0.);
    }
    rt.command(NOW, "scroll-down").unwrap();
    rt.input(NOW, Event::Key(KeyPress::new(Key::Up)));
    assert_eq!(rt.focused(), Some(FIRST_ID + 1));
    assert_eq!(rt.bounds(FIRST_ID + 1).unwrap().h, ROW);
}

#[test]
fn dragging_to_pins_cancel_and_jump_to_a_hidden_pin() {
    let mut rt = runtime();
    let id = FIRST_ID + 4;
    let row = rt.bounds(id).unwrap();
    let pins = Layout::new(Rect::new(0., 0., 960., 628.)).pins;
    let (x, y) = (pins.x + 8., pins.y + 48.);
    for cancel in [
        Some(Event::Input(Input::Cancel)),
        Some(Event::Key(KeyPress::new(Key::Escape))),
        None,
    ] {
        rt.input(
            NOW,
            Event::Input(Input::Press {
                x: row.x + 5.,
                y: row.y + 5.,
            }),
        );
        rt.input(
            NOW,
            Event::Input(Input::Move {
                x,
                y,
                pressed: true,
            }),
        );
        assert!(rt.model().drag.dragging());
        let cancelled = cancel.is_some();
        if let Some(event) = cancel {
            rt.input(NOW, event);
        }
        rt.input(NOW, Event::Input(Input::Release { x, y }));
        assert_eq!(rt.captured(), None);
        assert!(!rt.model().drag.captured());
        assert_eq!(rt.model().folder.pins.is_empty(), cancelled);
        assert_eq!(rt.model().folder.active(), Some(FIRST_ID));
    }
    rt.command(NOW, "folders-only").unwrap();
    assert!(rt.bounds(id).is_none());
    rt.input(NOW, Event::Input(Input::Activate(id | (1 << 31))));
    assert_eq!(rt.model().folder.active(), Some(id));
    assert!(rt.bounds(id).is_some());
    rt.command(NOW, "pin").unwrap();
    assert!(rt.model().folder.pins.is_empty());
}

#[test]
fn filter_keeps_focus_and_status_contains_no_names_queries_or_paths() {
    let mut rt = runtime();
    rt.command(NOW, "last").unwrap();
    let id = rt.model().folder.active().unwrap();
    rt.input(NOW, Event::Input(Input::Activate(SEARCH)));
    rt.input(
        NOW,
        Event::Edit {
            id: SEARCH,
            text: "private search".into(),
        },
    );
    assert_eq!(rt.focused(), Some(SEARCH));
    assert!(!rt.model().status().contains("private"));
    assert_eq!(rt.model().folder.len(), 0);
    assert_eq!(rt.model().folder.selected, Some(id));
    assert!(rt.command(NOW, "delete").is_err());
    rt.invoke(NOW, "filter", Some("")).unwrap();
    rt.command(NOW, "sort-size").unwrap();
    rt.input(
        NOW,
        Event::Resize {
            width: 640.,
            height: 440.,
        },
    );
    assert_eq!(rt.model().folder.active(), Some(id));
    assert_eq!(rt.bounds(id).unwrap().h, ROW);
    assert!(rt.model().rows().len() <= 11);
    let name = &rt.model().folder.entry(id).unwrap().name;
    assert!(!rt.model().status().contains(name));
}

#[test]
fn scrollbar_and_reveal_jump_across_the_whole_collection() {
    let mut rt = runtime();
    let p = Layout::new(Rect::new(0., 0., 960., 628.));
    let thumb = p.thumb(rt.model()).unwrap();
    let x = thumb.x + 1.;
    let y = p.rail.bottom();
    for event in [
        Input::Press { x, y: thumb.y + 1. },
        Input::Move {
            x,
            y,
            pressed: true,
        },
        Input::Release { x, y },
    ] {
        rt.input(NOW, Event::Input(event));
    }
    assert_eq!(rt.model().list.visible(0).end, 100_000);
    assert_eq!(rt.model().rows().len(), 14);
    assert!(rt.bounds(FIRST_ID).is_none());
    rt.input(NOW, Event::Input(Input::Activate(15)));
    assert!(rt.bounds(FIRST_ID).is_some());
    assert_eq!(rt.model().list.offset(), 0.);
}

// The accessible name stays complete even when the visible title is abbreviated.
fn painted_title(rt: &mut Runtime<Browser>, id: u32) -> String {
    let bounds = rt.bounds(id).unwrap();
    rt.draw(NOW)
        .commands()
        .iter()
        .find_map(|c| match c {
            lil_ui::scene::Command::Text(t)
                if t.color.a > 0. && t.clip.intersection(bounds).is_some() =>
            {
                Some(t.text.clone())
            }
            _ => None,
        })
        .expect("control has a visible label")
}

#[test]
fn kind_sort_stays_visible_and_interactive_when_the_window_narrows() {
    let mut rt = runtime();
    rt.command(NOW, "sort-kind").unwrap();
    rt.input(
        NOW,
        Event::Resize {
            width: 640.,
            height: 440.,
        },
    );
    assert_eq!(painted_title(&mut rt, 12), "Kind ↑");
    let kind = rt.bounds(12).unwrap();
    assert!(rt.bounds(11).unwrap().right() <= kind.x);
    assert!(kind.right() <= rt.bounds(13).unwrap().x);
    rt.input(NOW, Event::Input(Input::Activate(12)));
    assert_eq!(painted_title(&mut rt, 12), "Kind ↓");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.id == 12 && e.label.contains("descending"))
    );
    rt.command(NOW, "sort-size").unwrap();
    assert_eq!(painted_title(&mut rt, 12), "Kind");
    assert_eq!(painted_title(&mut rt, 13), "Size ↑");
}

#[test]
fn pins_distinguish_file_numbers_without_shortening_accessible_names() {
    let mut rt = runtime();
    rt.invoke(NOW, "filter", Some("Presentation.zip")).unwrap();
    rt.command(NOW, "first").unwrap();
    for _ in 1..=4 {
        rt.command(NOW, "next").unwrap();
        rt.command(NOW, "pin").unwrap();
    }
    let pins = rt.model().folder.pins.clone();
    for width in [640., 960.] {
        rt.input(
            NOW,
            Event::Resize {
                width,
                height: 440.,
            },
        );
        for (i, id) in pins.iter().enumerate() {
            let pin = id | (1 << 31);
            let number = format!("{:05}", i + 1);
            let name = format!("Studio {number} · Presentation.zip");
            assert!(painted_title(&mut rt, pin).contains(&number));
            assert!(rt.elements().iter().any(|e| e.id == pin && e.label == name));
        }
    }
}

#[test]
fn pins_show_differences_in_both_the_project_number_and_the_filename() {
    let mut rt = Runtime::new(Browser::new(None).unwrap(), 640., 440.);
    for project in ["00001", "00002"] {
        for file in ["Palette.svg", "Presentation.zip"] {
            let name = format!("Studio {project} · {file}");
            rt.invoke(NOW, "filter", Some(&name)).unwrap();
            rt.command(NOW, "first").unwrap();
            rt.command(NOW, "pin").unwrap();
        }
    }
    let mut labels = std::collections::HashSet::new();
    for id in rt.model().folder.pins.clone() {
        labels.insert(painted_title(&mut rt, id | (1 << 31)));
    }
    assert_eq!(labels.len(), 4, "{labels:?}");
}

#[test]
fn escape_cancels_a_scrollbar_drag_until_the_next_press() {
    let mut rt = runtime();
    let p = Layout::new(Rect::new(0., 0., 960., 628.));
    let thumb = p.thumb(rt.model()).unwrap();
    let x = thumb.x + 1.;
    rt.input(NOW, Event::Input(Input::Press { x, y: thumb.y + 1. }));
    rt.input(NOW, Event::Key(KeyPress::new(Key::Escape)));
    rt.input(
        NOW,
        Event::Input(Input::Move {
            x,
            y: p.rail.bottom(),
            pressed: true,
        }),
    );
    assert_eq!(rt.model().list.offset(), 0.);
}

#[test]
fn a_click_elsewhere_interrupts_a_folder_double_click() {
    let mut rt = runtime();
    let r = rt.bounds(FIRST_ID).unwrap();
    let at = (r.x + 16., r.y + 16.);
    for (ms, (x, y)) in [(10, at), (125, (48., 65.)), (230, at)] {
        for input in [Input::Press { x, y }, Input::Release { x, y }] {
            rt.input(Duration::from_millis(ms), Event::Input(input));
        }
    }
    assert!(!rt.model().can_go_back());
    let (x, y) = at;
    for input in [Input::Press { x, y }, Input::Release { x, y }] {
        rt.input(Duration::from_millis(310), Event::Input(input));
    }
    assert!(rt.model().can_go_back());
}
