use lil_ui::{App, ButtonStyle, Event, Input, MenuItem, MenuRole, Rect, Runtime, Ui};
use std::time::Duration;

const NOW: Duration = Duration::ZERO;

#[derive(Default)]
struct Files {
    owner: u32,
    pinned: bool,
    activation: Option<u32>,
}

#[derive(Clone, Copy)]
enum Command {
    Pin,
    Next,
    Reject,
}

impl App for Files {
    type Action = Command;

    fn view(&self, ui: &mut Ui<Command>) {
        ui.field(1, Rect::new(0., 0., 90., 20.), "", "Find");
        let row = Rect::new(10., 30., 100., 40.);
        ui.button(2, row, "Next", Command::Next, ButtonStyle::default());
        ui.with_clip(Rect::new(20., 25., 70., 40.), |ui| {
            ui.context_menu(
                self.owner,
                row,
                [
                    MenuItem::header("File"),
                    MenuItem::new(3, "Pin", Command::Pin)
                        .symbol("pin")
                        .checked(self.pinned),
                    MenuItem::separator(),
                    MenuItem::submenu(
                        "Move",
                        [MenuItem::submenu(
                            "Recent",
                            [MenuItem::new(4, "Next", Command::Next).radio(true)],
                        )],
                    )
                    .enabled(!self.pinned),
                    MenuItem::new(5, "Share", Command::Pin)
                        .mixed()
                        .enabled(false),
                    MenuItem::submenu("Empty", []),
                    MenuItem::new(6, "Delete", Command::Reject).destructive(),
                ],
            );
        });
    }

    fn event(&mut self, event: &Event, _: lil_ui::Context) -> bool {
        if let Event::Input(Input::Activate(id)) = event {
            self.activation = Some(*id);
        }
        false
    }

    fn update(&mut self, action: Command) -> Result<(), String> {
        match action {
            Command::Pin => self.pinned = !self.pinned,
            Command::Next => self.owner += 1,
            Command::Reject => return Err("read only".into()),
        }
        Ok(())
    }
}

#[test]
fn hosts_receive_rows_in_order_with_one_clipped_region_per_tree() {
    use MenuRole::*;
    let mut rt = Runtime::new(Files::default(), 80., 70.);
    let rows = rt.system_controls().menu_entries();
    assert!(
        rows.iter()
            .all(|row| row.owner == 0 && row.bounds == Rect::new(20., 30., 60., 35.))
    );
    assert_eq!(
        rows.iter()
            .map(|r| (r.id, r.depth, r.role, r.enabled))
            .collect::<Vec<_>>(),
        [
            (0, 0, Header, false),
            (3, 0, Check, true),
            (0, 0, Separator, false),
            (0, 0, Submenu, true),
            (0, 1, Submenu, true),
            (4, 2, Radio, true),
            (5, 0, Mixed, false),
            (0, 0, Submenu, false),
            (6, 0, Action, true),
        ]
    );
    assert_eq!(rows[1].symbol, Some("pin"));
    assert!(rows[5].selected && rows[8].destructive);
    assert_eq!(rt.elements().len(), 2);
    assert_eq!(rt.bounds(3), None);
    assert!(!rt.inspect().contains("Delete"));

    rt.input(
        NOW,
        Event::Resize {
            width: 20.,
            height: 70.,
        },
    );
    assert!(rt.system_controls().menu_entries().is_empty());
    assert!(!rt.activate_menu(NOW, 0, 3).handled);
    assert!(!rt.input(NOW, Event::Input(Input::Activate(3))).handled);
}

#[test]
fn menu_commands_leave_focus_in_the_view_and_cancel_pending_clicks() {
    let mut rt = Runtime::new(Files::default(), 120., 80.);
    for expected in [1, 2, 1] {
        rt.input(NOW, Event::Input(Input::Tab { reverse: false }));
        assert_eq!(rt.focused(), Some(expected));
    }
    assert!(rt.input(NOW, Event::Input(Input::Activate(3))).handled);
    assert!(rt.model().pinned && rt.system_controls().menu_entries()[1].selected);
    assert_eq!(rt.native_editors().field.unwrap().id, 1);
    rt.input(NOW, Event::Input(Input::Press { x: 30., y: 40. }));
    assert_eq!(rt.captured(), Some(2));
    assert!(rt.activate_menu(NOW, 0, 6).handled);
    assert_eq!(rt.take_error().as_deref(), Some("read only"));
    assert_eq!((rt.focused(), rt.captured()), (Some(2), None));
    rt.input(NOW, Event::Input(Input::Release { x: 30., y: 40. }));
    assert_eq!(rt.model().owner, 0);
}

#[test]
fn disabled_branches_and_replaced_owners_reject_stale_activation() {
    let mut rt = Runtime::new(Files::default(), 120., 80.);
    assert!(rt.activate_menu(NOW, 0, 3).handled);
    assert!(
        rt.system_controls().menu_entries()[3..=5]
            .iter()
            .all(|r| !r.enabled)
    );
    for id in [0, 2, 4, 5] {
        assert!(!rt.activate_menu(NOW, 0, id).handled);
    }
    assert!(!rt.input(NOW, Event::Input(Input::Activate(4))).handled);
    assert_eq!(rt.model().activation, Some(3));
    assert!(rt.activate_menu(NOW, 0, 3).handled);
    assert!(rt.activate_menu(NOW, 0, 4).handled);
    assert_eq!(rt.model().owner, 1);
    assert!(!rt.activate_menu(NOW, 0, 3).handled);
    assert_eq!(rt.model().activation, Some(4));
    assert!(rt.activate_menu(NOW, 1, 3).handled);
    assert_eq!(rt.model().activation, Some(3));
    assert!(rt.model().pinned);
}

#[test]
fn a_tick_that_replaces_the_owner_invalidates_an_incoming_command() {
    struct Slideshow {
        slide: u32,
        pinned: Option<u32>,
    }
    impl App for Slideshow {
        type Action = u32;
        fn view(&self, ui: &mut Ui<u32>) {
            ui.context_menu(
                self.slide,
                ui.bounds(),
                [MenuItem::new(1, "Pin", self.slide)],
            );
        }
        fn animate(&mut self, at: Duration, _: bool) -> bool {
            self.slide = at.as_secs() as u32;
            true
        }
        fn update(&mut self, slide: u32) -> Result<(), String> {
            self.pinned = Some(slide);
            Ok(())
        }
    }
    let mut rt = Runtime::new(
        Slideshow {
            slide: 0,
            pinned: None,
        },
        100.,
        60.,
    );
    let at = Duration::from_secs(1);
    let pin = Event::Input(Input::Activate(1));
    assert!(!rt.input(at, pin.clone()).handled);
    assert_eq!(rt.model().pinned, None);
    assert!(rt.input(at, pin).handled);
    assert_eq!(rt.model().pinned, Some(1));
}

#[test]
#[should_panic(expected = "unique, nonzero menu command id")]
fn even_a_disabled_menu_command_cannot_shadow_a_control() {
    struct Duplicate;
    impl App for Duplicate {
        type Action = ();
        fn view(&self, ui: &mut Ui<()>) {
            ui.field(1, ui.bounds(), "", "Name");
            ui.context_menu(
                0,
                ui.bounds(),
                [MenuItem::new(1, "Edit", ()).enabled(false)],
            );
        }
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
    }
    Runtime::new(Duplicate, 100., 60.);
}
