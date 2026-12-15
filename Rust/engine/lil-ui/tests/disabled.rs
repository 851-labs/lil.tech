use lil_ui::{
    Action, Align, App, ButtonStyle, Color, Control, DrawOptions, Event, Input, Key, KeyPress,
    Rect, Role, Runtime, SystemStyle, Ui, Widget,
    scene::{Command, TextOverflow},
};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;
const SEGMENTS: [u32; 4] = [4, 5, 6, 7];

struct Form {
    selected: u32,
    enabled: [bool; 4],
}

#[derive(Clone, Copy)]
enum Change {
    Select(u32),
    DisableSelected,
    DisableAll,
}

impl App for Form {
    type Action = Change;
    const ACTIONS: &'static [Action<Change>] = &[
        Action::new(
            "disable",
            "Disable selected option",
            Change::DisableSelected,
        ),
        Action::new("lock", "Disable all options", Change::DisableAll),
    ];

    fn view(&self, ui: &mut Ui<Change>) {
        let row = |y| Rect::new(0., y, 240., 30.);
        for (id, y, label, checked) in [(1, 0., "Off", false), (2, 30., "On", true)] {
            ui.system_switch_control(
                id,
                row(y),
                Control::toggle(label, checked, Change::Select(id)).enabled(false),
            );
        }
        ui.button(
            3,
            row(60.),
            "Before",
            Change::Select(3),
            ButtonStyle::default(),
        );
        ui.segmented_controls(
            row(90.),
            SEGMENTS.map(|id| {
                let option =
                    Control::choice(id.to_string(), id == self.selected, Change::Select(id));
                (id, option.enabled(self.enabled[(id - 4) as usize]))
            }),
        );
        ui.button(
            8,
            row(120.),
            "After",
            Change::Select(8),
            ButtonStyle::default(),
        );
    }

    fn update(&mut self, action: Change) -> Result<(), String> {
        match action {
            Change::Select(id) => self.selected = id,
            Change::DisableSelected => self.enabled[(self.selected - 4) as usize] = false,
            Change::DisableAll => self.enabled.fill(false),
        }
        Ok(())
    }
}

fn style() -> SystemStyle {
    SystemStyle {
        text: Color::rgb(0x111111),
        control: Color::rgb(0xffffff),
        accent: Color::rgb(0x2379e8),
        selection: Color::rgb(0x225db5),
        selected_text: Color::rgb(0xffffff),
        focus: Color::rgb(0x278adc),
        body: 13.,
        ..Default::default()
    }
}

#[test]
fn scrolling_clips_system_controls_without_repositioning_their_labels() {
    let mut rt = Runtime::new(
        Form {
            selected: 6,
            enabled: [false, true, false, true],
        },
        240.,
        150.,
    );
    let palette = style();
    rt.set_system_style(Some(palette));
    let mounted = rt.draw_hosted(NOW, DrawOptions::default());
    let mut label = mounted
        .commands()
        .iter()
        .find_map(|cmd| match cmd {
            Command::Text(t) if t.text == "On" => Some(t.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(label.align, Align::Left);
    assert_eq!(label.overflow, TextOverflow::Ellipsis);
    let resize = |height| Event::Resize {
        width: 240.,
        height,
    };
    rt.input(NOW, resize(45.));
    assert_eq!(rt.system_controls().widget(2), Some(Widget::Switch));
    let clipped = rt.draw_hosted(NOW, DrawOptions::default());
    label.clip.h = 15.;
    assert!(clipped.commands().contains(&Command::Text(label)));
    assert!(
        !clipped
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, Command::Quad(_)))
    );
    let (toggle, _, slot) = rt.system_widgets().find(|(el, _, _)| el.id == 2).unwrap();
    assert!(!toggle.enabled);
    assert_eq!(toggle.bounds, Rect::new(0., 30., 240., 15.));
    assert_eq!(slot, Rect::new(0., 30., 240., 30.));

    rt.input(NOW, resize(105.));
    assert_eq!(rt.system_controls().widget(6), Some(Widget::Segment(4)));
    let (choice, _, slot) = rt.system_widgets().find(|(el, _, _)| el.id == 6).unwrap();
    assert_eq!(choice.role, Role::Choice { selected: true });
    assert!(!choice.enabled);
    assert_eq!(choice.bounds, Rect::new(120., 90., 60., 15.));
    assert_eq!(slot, Rect::new(120., 90., 60., 30.));
    let frame = rt.draw_hosted(NOW, DrawOptions::default());
    assert!(
        !frame
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, Command::Text(t) if t.text=="6"))
    );
    assert!(
        !rt.input(NOW, Event::Input(Input::Press { x: 90., y: 110. }))
            .handled
    );
    assert_eq!(rt.focused(), None);
}

fn tab(rt: &mut Runtime<Form>, reverse: bool, expected: u32) {
    assert!(rt.input(NOW, Event::Input(Input::Tab { reverse })).handled);
    assert_eq!(rt.focused(), Some(expected));
}

#[test]
fn disabled_switches_keep_their_values_and_ignore_both_label_and_switch_clicks() {
    for appearance in [None, Some(style())] {
        let mut rt = Runtime::new(
            Form {
                selected: 5,
                enabled: [true; 4],
            },
            240.,
            150.,
        );
        rt.set_system_style(appearance);
        let frame = rt.draw_hosted(NOW, DrawOptions::default());
        for (id, y, checked) in [(1, 15., false), (2, 45., true)] {
            let el = &rt.elements()[(id - 1) as usize];
            assert_eq!(el.role, Role::Toggle { checked });
            assert!(!el.enabled);
            assert_eq!(
                rt.system_controls().widget(id),
                appearance.map(|_| Widget::Switch)
            );
            assert!(frame.commands().iter().any(|cmd| {
                matches!(cmd, Command::Text(t) if t.text == el.label && t.color.a == 0.44)
            }));
            assert!(!rt.input(NOW, Event::Input(Input::Activate(id))).handled);
            for x in [10., 220.] {
                assert!(!rt.input(NOW, Event::Input(Input::Press { x, y })).handled);
                assert!(!rt.input(NOW, Event::Input(Input::Release { x, y })).handled);
            }
        }
        assert_eq!((rt.model().selected, rt.focused()), (5, None));
        tab(&mut rt, false, 3);
    }
}

#[test]
fn hosted_groups_keep_one_tab_stop_for_every_enabled_subset_and_selection() {
    for mask in 0..16 {
        let enabled = std::array::from_fn(|index| mask & (1 << index) != 0);
        for selected in [0, 4, 5, 6, 7] {
            let mut rt = Runtime::new(Form { selected, enabled }, 240., 150.);
            rt.set_system_style(Some(style()));
            let mut available = Vec::new();
            for (id, enabled) in SEGMENTS.into_iter().zip(enabled) {
                let el = &rt.elements()[(id - 1) as usize];
                assert_eq!(
                    el.role,
                    Role::Choice {
                        selected: id == selected
                    }
                );
                assert_eq!(el.enabled, enabled);
                assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(4)));
                if enabled {
                    available.push(id);
                } else {
                    let x = el.bounds.x + el.bounds.w / 2.;
                    let y = el.bounds.y + el.bounds.h / 2.;
                    assert!(!rt.input(NOW, Event::Input(Input::Press { x, y })).handled);
                    assert!(!rt.input(NOW, Event::Input(Input::Release { x, y })).handled);
                    assert!(!rt.input(NOW, Event::Input(Input::Activate(id))).handled);
                }
            }
            let target = available
                .contains(&selected)
                .then_some(selected)
                .or_else(|| available.first().copied());
            tab(&mut rt, false, 3);
            if let Some(id) = target {
                tab(&mut rt, false, id);
            }
            tab(&mut rt, false, 8);
            if let Some(id) = target {
                tab(&mut rt, true, id);
            }
            tab(&mut rt, true, 3);
            assert_eq!(rt.model().selected, selected);
            if let Some(id) = target {
                tab(&mut rt, false, id);
                assert!(rt.input(NOW, Event::Key(KeyPress::new(Key::Space))).handled);
                assert_eq!(rt.model().selected, id);
            }
        }
    }
}

#[test]
fn disabling_the_focused_segment_cancels_capture_and_moves_focus_within_the_group() {
    let mut rt = Runtime::new(
        Form {
            selected: 6,
            enabled: [false, true, true, false],
        },
        240.,
        150.,
    );
    rt.set_system_style(Some(style()));
    rt.input(NOW, Event::Input(Input::Press { x: 140., y: 100. }));
    assert_eq!(rt.captured(), Some(6));
    rt.command(NOW, "disable").unwrap();
    assert_eq!((rt.focused(), rt.captured()), (Some(5), None));
    assert!(
        !rt.input(NOW, Event::Input(Input::Release { x: 140., y: 100. }))
            .handled
    );
    assert!(!rt.input(NOW, Event::Input(Input::Activate(6))).handled);
    assert_eq!(rt.model().selected, 6);
    assert!(rt.input(NOW, Event::Key(KeyPress::new(Key::Enter))).handled);
    assert_eq!(rt.model().selected, 5);
    rt.command(NOW, "lock").unwrap();
    assert_eq!(rt.focused(), None);
    tab(&mut rt, false, 3);
    tab(&mut rt, false, 8);
}

#[test]
fn portable_and_clipped_native_groups_both_skip_disabled_choices() {
    for (width, appearance) in [(240., None), (220., Some(style()))] {
        let mut rt = Runtime::new(
            Form {
                selected: 6,
                enabled: [false, true, false, true],
            },
            width,
            150.,
        );
        rt.set_system_style(appearance);
        let frame = rt.draw_hosted(NOW, DrawOptions::default());
        if appearance.is_some() {
            assert_eq!(rt.system_controls().widget(4), Some(Widget::Segment(4)));
            assert_eq!(rt.bounds(7), Some(Rect::new(180., 90., 40., 30.)));
            assert!(
                !frame
                    .commands()
                    .iter()
                    .any(|cmd| matches!(cmd, Command::Text(t) if t.text == "6"))
            );
            tab(&mut rt, false, 3);
            tab(&mut rt, false, 5);
        } else {
            assert_eq!(rt.system_controls().widget(4), None);
            assert!(frame.commands().iter().any(
                |cmd| matches!(cmd, Command::Text(t) if t.text == "✓ 6" && t.color.a == 0.44)
            ));
            for id in [3, 5, 7] {
                tab(&mut rt, false, id);
            }
        }
        rt.set_system_style(Some(style()));
        rt.input(
            NOW,
            Event::Resize {
                width: 240.,
                height: 150.,
            },
        );
        assert_eq!(rt.focused(), Some(5));
        assert_eq!(rt.model().selected, 6);
        tab(&mut rt, false, 8);
    }
}
