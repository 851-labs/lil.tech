use std::time::Duration;

use lil_layout::{Direction, Rect, TabId};
use lil_session::{Action, Selection, Session, TabGone};

const START: Duration = Duration::from_secs(2);

fn two_tabs() -> Session {
    let mut session = Session::default();
    session.set_bounds(Rect::new(0., 0., 960., 40.), Rect::new(0., 40., 960., 640.));
    session.dispatch(Duration::ZERO, Action::NewTab);
    assert!(!session.advance_to(START));
    session
}

#[test]
fn selection_follows_the_id_when_the_tab_changes_places() {
    let mut session = two_tabs();
    let first = session.workspace().tab_ids()[0];
    let target = session.selection();

    session.dispatch(START, Action::MoveTab { forward: false });
    assert_eq!(session.workspace().tab_ids(), [target.active_tab, first]);
    session.dispatch(START, Action::GoToTab(1));
    assert_eq!(session.selection().active_tab, first);

    assert_eq!(session.select_tab(START, target.active_tab), Ok(target));
    assert_eq!(session.selection(), target);
}

#[test]
fn selection_reports_the_tabs_own_focus_before_the_view_arrives() {
    let mut session = two_tabs();
    let original = session.selection();
    session.dispatch(START, Action::Split(Direction::Down));
    let split = session.selection();
    assert_ne!(split.focused_pane, original.focused_pane);
    session.dispatch(START, Action::GoToTab(0));
    let later = START + Duration::from_secs(2);
    assert_eq!(session.select_tab(later, split.active_tab), Ok(split));
    assert!(!session.workspace().shows_active_tab());

    session.dispatch(later, Action::ClosePane);
    assert_eq!(session.selection(), original);
    assert_eq!(session.select_tab(later, original.active_tab), Ok(original));
}

#[test]
fn a_closing_tab_disappears_from_the_live_order_before_the_frame() {
    let mut session = two_tabs();
    let closing = session.selection().active_tab;
    session.dispatch(START, Action::CloseTab);
    let survivor = session.selection();
    let at = START + Duration::from_millis(65);
    assert_eq!(session.select_tab(at, closing), Err(TabGone(closing)));
    assert_eq!(session.time(), at);
    assert_eq!(session.selection(), survivor);
    assert_eq!(session.workspace().tab_ids(), [survivor.active_tab]);
    let frame = session.workspace().frame();
    let tab = frame.tabs.iter().find(|tab| tab.id == closing).unwrap();
    assert!(0. < tab.presence && tab.presence < 1.);

    let end = START + Duration::from_secs(2);
    assert_eq!(session.select_tab(end, closing), Err(TabGone(closing)));
    assert_eq!(session.workspace().frame().tabs.len(), 1);
    assert_eq!(session.selection(), survivor);
}

#[test]
fn the_last_panes_replacement_does_not_inherit_the_old_tab_id() {
    let mut session = Session::default();
    let old = session.selection();
    session.dispatch(Duration::ZERO, Action::ClosePane);
    let replacement = session.selection();
    assert_ne!(old.active_tab, replacement.active_tab);
    assert_ne!(old.focused_pane, replacement.focused_pane);
    for missing in [old.active_tab, TabId(0)] {
        assert_eq!(
            session.select_tab(Duration::ZERO, missing),
            Err(TabGone(missing))
        );
        assert_eq!(session.selection(), replacement);
    }
}

#[test]
fn a_press_and_a_command_select_the_same_tab_and_focus() {
    let mut clicked = two_tabs();
    let mut commanded = two_tabs();
    let tab = &clicked.workspace().frame().tabs[0];
    clicked.press_tab(START, tab.id, tab.pill.x + 10.);
    let selected = commanded.select_tab(START, tab.id).unwrap();
    assert_eq!(selected.active_tab, tab.id);
    assert_eq!(clicked.selection(), selected);

    let later = START + Duration::from_millis(70);
    clicked.advance_to(later);
    commanded.advance_to(later);
    assert_eq!(
        clicked.workspace().frame().indicator,
        commanded.workspace().frame().indicator
    );
}

#[test]
fn a_stale_press_cannot_start_a_drag() {
    let mut session = two_tabs();
    let closing = session.selection().active_tab;
    session.dispatch(START, Action::CloseTab);
    let survivor = session.selection();
    session.press_tab(START, closing, 200.);
    assert!(!session.move_pointer(START, 240., 10.));
    assert_eq!(session.workspace().held_tab(), None);
    assert_eq!(session.selection(), survivor);
}

#[test]
fn selecting_the_active_tab_keeps_motion_and_focus() {
    let mut session = two_tabs();
    let mut reference = two_tabs();
    for s in [&mut session, &mut reference] {
        s.dispatch(START, Action::GoToTab(0));
    }
    let selected = session.selection();
    for ms in [0, 65, 90, 200, 500] {
        let at = START + Duration::from_millis(ms);
        reference.advance_to(at);
        assert_eq!(session.select_tab(at, selected.active_tab), Ok(selected));
        assert_eq!(
            session.workspace().frame().indicator,
            reference.workspace().frame().indicator
        );
    }
}

#[test]
fn commands_follow_dispatch_timing_even_for_tied_and_late_events() {
    let mut session = two_tabs();
    let mut reference = two_tabs();
    let tabs = session.workspace().tab_ids();
    for (ms, index) in [(0, 0), (65, 1), (65, 0), (32, 1), (110, 0)] {
        let at = START + Duration::from_millis(ms);
        reference.dispatch(at, Action::GoToTab(index));
        let expected = Selection {
            active_tab: reference.workspace().active_tab(),
            focused_pane: reference.workspace().focused_pane(),
        };
        assert_eq!(session.select_tab(at, tabs[index]), Ok(expected));
        assert_eq!(session.time(), reference.time());
        assert_eq!(
            session.workspace().frame().indicator,
            reference.workspace().frame().indicator
        );
    }
}
