use std::time::Duration;

use lil_layout::{Direction, PaneId, Rect, TabId};
use lil_session::{Action, Session};

const NEXT: Action = Action::NextTab { forward: true };
const RATES: [u32; 6] = [30, 60, 90, 120, 144, 240];

fn five_tabs() -> Session {
    let mut session = Session::default();
    session.set_bounds(
        Rect::new(0., 0., 1050., 40.),
        Rect::new(0., 40., 1050., 740.),
    );
    for _ in 1..5 {
        session.dispatch(Duration::ZERO, Action::NewTab);
    }
    session.dispatch(Duration::ZERO, Action::GoToTab(0));
    assert!(!session.advance_to(Duration::from_secs(2)));
    session
}

/// Supply only the display opportunities strictly before an input. The session
/// decides what happens between the last frame and the input itself.
struct Display {
    start: Duration,
    hz: u32,
    frame: u32,
}

impl Display {
    fn new(start: Duration, hz: u32) -> Self {
        Self {
            start,
            hz,
            frame: 1,
        }
    }

    fn before(&mut self, session: &mut Session, at: Duration) {
        if self.hz == 0 {
            return; // No redraws between inputs.
        }
        loop {
            let next = self.start + Duration::from_secs_f64(self.frame as f64 / self.hz as f64);
            if next >= at {
                break;
            }
            session.advance_to(next);
            self.frame += 1;
        }
    }
}

#[test]
fn held_next_tab_uses_the_input_time_at_every_refresh_rate() {
    for hz in RATES {
        let mut session = five_tabs();
        let start = session.time();
        let mut display = Display::new(start, hz);
        session.dispatch(start, NEXT);
        assert_eq!(session.workspace().active_tab(), TabId(2));
        for ms in [265, 299, 334, 368] {
            let at = start + Duration::from_millis(ms);
            display.before(&mut session, at);
            assert_eq!(session.repeat(at, NEXT), ms == 265, "{hz} Hz at {ms} ms");
            assert_eq!(
                session.workspace().active_tab(),
                TabId(3),
                "{hz} Hz at {ms} ms"
            );
        }
    }
}

#[test]
fn holding_a_tab_key_wraps_in_order_and_stops_on_release() {
    for forward in [true, false] {
        let action = Action::NextTab { forward };
        let order = if forward {
            [2, 3, 4, 5, 1]
        } else {
            [5, 4, 3, 2, 1]
        };
        let visits = RATES.map(|hz| {
            let mut session = five_tabs();
            let start = session.time();
            let mut display = Display::new(start, hz);
            session.dispatch(start, action);
            let mut tabs = vec![session.workspace().active_tab()];
            // Hold for three seconds with a 250 ms delay and 30 repeats per second.
            let first_repeat = start + Duration::from_millis(250);
            for i in 0.. {
                let at = first_repeat + Duration::from_secs_f64(i as f64 / 30.);
                if at >= start + Duration::from_secs(3) {
                    break;
                }
                display.before(&mut session, at);
                let ran = session.repeat(at, action);
                let active = session.workspace().active_tab();
                assert_eq!(ran, active != *tabs.last().unwrap());
                if ran {
                    tabs.push(active);
                }
            }
            let released = *tabs.last().unwrap();
            let end = start + Duration::from_secs(5);
            display.before(&mut session, end);
            assert!(!session.advance_to(end));
            assert_eq!(session.workspace().active_tab(), released);
            assert!(session.workspace().shows_active_tab());
            assert!(tabs.len() > order.len());
            for (i, tab) in tabs.iter().enumerate() {
                assert_eq!(*tab, TabId(order[i % order.len()]), "{hz} Hz at step {i}");
            }
            tabs
        });
        assert!(visits.iter().all(|tabs| *tabs == visits[0]), "{visits:?}");
    }
}

#[test]
fn finishing_keeps_input_time_and_allows_the_next_repeat_before_redraw() {
    let mut session = five_tabs();
    let at = session.time() + Duration::from_millis(13);
    session.dispatch(at, NEXT);
    for tab in [2, 3, 4] {
        session.finish_animations();
        assert_eq!(session.time(), at);
        assert_eq!(session.workspace().active_tab(), TabId(tab));
        assert!(session.workspace().shows_active_tab());
        assert!(session.repeat(at, NEXT));
    }
    session.dispatch(at, Action::Split(Direction::Right));
    let right = session.workspace().focused_pane();
    let focus = Action::FocusNext { forward: true };
    session.finish_animations();
    assert!(session.repeat(at, focus));
    assert_ne!(session.workspace().focused_pane(), right);
    session.finish_animations();
    assert!(session.repeat(at, focus));
    assert_eq!(session.workspace().focused_pane(), right);
    session.finish_animations();
    assert_eq!(session.time(), at);
    assert!(!session.advance_to(at));
}

#[test]
fn separate_presses_run_in_order_even_at_the_same_time() {
    let mut session = five_tabs();
    let start = session.time();
    for (ms, tab) in [(0, 2), (1, 3), (1, 4), (2, 5), (3, 1)] {
        session.dispatch(start + Duration::from_millis(ms), NEXT);
        assert_eq!(session.workspace().active_tab(), TabId(tab));
    }
}

#[test]
fn repeats_work_without_a_redraw_and_a_late_event_cannot_rewind_motion() {
    let mut session = five_tabs();
    let start = session.time();
    let previous = Action::NextTab { forward: false };
    session.dispatch(start, previous);
    assert!(!session.repeat(start, previous));
    assert_eq!(session.workspace().active_tab(), TabId(5));
    let later = start + Duration::from_secs(1);
    assert!(session.repeat(later, previous));
    assert_eq!(session.workspace().active_tab(), TabId(4));
    session.dispatch(start, NEXT);
    assert_eq!(session.time(), later);
    assert_eq!(session.workspace().active_tab(), TabId(5));
}

fn split() -> Session {
    let mut session = Session::default();
    session.set_bounds(
        Rect::new(80., 0., 920., 36.),
        Rect::new(4., 40., 992., 656.),
    );
    session.dispatch(Duration::ZERO, Action::Split(Direction::Right));
    session
}

fn panes(session: &Session) -> Vec<(PaneId, Rect)> {
    let frame = session.workspace().frame();
    let content = frame.tabs[0].content.as_ref().unwrap();
    content
        .panes
        .iter()
        .map(|pane| (pane.id, pane.rect))
        .collect()
}

#[test]
fn reducing_motion_during_a_split_finishes_it_at_the_same_timestamp() {
    let mut session = split();
    let at = Duration::from_millis(65);
    assert!(session.advance_to(at));
    let focused = session.workspace().focused_pane();
    let opening = panes(&session);
    session.finish_animations();
    let settled = panes(&session);
    assert_ne!(opening, settled);
    assert_eq!(settled[0].1.w, settled[1].1.w);
    assert_eq!(session.workspace().focused_pane(), focused);
    assert_eq!(session.time(), at);
    assert!(!session.advance_to(at));
    session.dispatch(at, Action::ClosePane);
    session.finish_animations();
    assert_eq!(panes(&session).len(), 1);
    assert_ne!(session.workspace().focused_pane(), focused);
    assert_eq!(session.time(), at);
}

#[test]
fn interrupted_split_agrees_across_redraw_schedules() {
    // Just before, on and after the 50 ms frame at 60 Hz, plus the original 65 ms case.
    for micros in [32_000, 49_990, 50_000, 50_010, 65_000, 70_000, 85_000] {
        let widths = RATES.map(|hz| {
            let mut session = split();
            let opening = session.workspace().focused_pane();
            let close = Duration::from_micros(micros);
            let end = Duration::from_millis(100);
            let mut display = Display::new(Duration::ZERO, hz);
            display.before(&mut session, close);
            session.dispatch(close, Action::ClosePane);
            display.before(&mut session, end);
            session.advance_to(end);
            let (_, rect) = panes(&session)
                .into_iter()
                .find(|(id, _)| *id == opening)
                .unwrap();
            rect.w
        });
        assert!(widths.iter().all(|&w| 0. < w && w < 992.));
        let min = widths.into_iter().fold(f32::INFINITY, f32::min);
        let max = widths.into_iter().fold(f32::NEG_INFINITY, f32::max);
        assert!(max - min < 0.01, "Closed at {micros} µs, widths {widths:?}");
    }
}

#[test]
fn closing_a_pane_moves_focus_before_the_pane_disappears() {
    let mut session = split();
    let opening = session.workspace().focused_pane();
    session.dispatch(Duration::from_millis(65), Action::ClosePane);
    let focused = session.workspace().focused_pane();
    assert_ne!(focused, opening);
    assert_eq!(session.workspace().pane_ids(), [focused]);
    assert!(panes(&session).iter().any(|(id, _)| *id == opening));
    assert!(!session.advance_to(Duration::from_secs(2)));
    assert_eq!(panes(&session).len(), 1);
    assert_eq!(panes(&session)[0].0, focused);
}

#[test]
fn reading_a_frame_twice_preserves_geometry_and_focus() {
    let mut session = split();
    session.advance_to(Duration::from_millis(65));
    let snapshot = || {
        let workspace = session.workspace();
        (
            workspace.active_tab(),
            workspace.focused_pane(),
            panes(&session),
        )
    };
    let before = snapshot();
    assert_eq!(before.2.len(), 2);
    assert_eq!(before, snapshot());
}

#[test]
fn repeats_follow_the_binding_even_when_motion_is_in_progress() {
    let mut session = split();
    let now = Duration::from_secs(1);
    let focus = Action::FocusNext { forward: true };
    session.dispatch(now, focus);
    assert!(!session.repeat(now, focus));
    assert!(session.repeat(now + Duration::from_secs(1), focus));
    let now = session.time();
    assert!(session.repeat(now, Action::Split(Direction::Down)));
    assert_eq!(session.workspace().pane_ids().len(), 3);
    session.dispatch(now, Action::ToggleZoom);
    assert!(!session.repeat(now, Action::ToggleZoom));
    assert!(session.workspace().is_zoomed());
}

#[test]
fn a_tab_press_selects_immediately_and_a_drag_only_starts_past_four_points() {
    let mut session = five_tabs();
    let tab = &session.workspace().frame().tabs[1];
    let x = tab.pill.x + 20.;
    let now = session.time();
    session.press_tab(now, tab.id, x);
    assert_eq!(session.workspace().active_tab(), tab.id);
    assert!(!session.move_pointer(now, x + 4., 0.));
    assert_eq!(session.workspace().held_tab(), None);
    assert!(session.move_pointer(now, x + 5., 0.));
    assert_eq!(session.workspace().held_tab(), Some(tab.id));
    assert_eq!(session.workspace().frame().tabs[1].pill, tab.pill);
    assert!(session.release_pointer(now, x + 5., 0.));
    assert_eq!(session.workspace().held_tab(), None);
    assert!(!session.move_pointer(now, x + 10., 0.));
}

#[test]
fn a_divider_keeps_its_grab_offset_until_release() {
    let mut session = split();
    session.advance_to(Duration::from_secs(1));
    let divider = |s: &Session| {
        s.workspace().frame().tabs[0]
            .content
            .as_ref()
            .unwrap()
            .dividers[0]
    };
    let before = divider(&session);
    let x = before.rect.x + 1.;
    let now = session.time();
    session.press_divider(now, before, x, 90.);
    assert_eq!(session.dragged_divider(), Some(before.id));
    assert!(session.move_pointer(now, x + 30., 140.));
    assert!((divider(&session).rect.x - before.rect.x - 30.).abs() < 0.01);
    assert!(session.release_pointer(now, x + 40., 140.));
    assert!((divider(&session).rect.x - before.rect.x - 40.).abs() < 0.01);
    assert_eq!(session.dragged_divider(), None);
}

fn tab_x(session: &Session) -> f32 {
    session
        .workspace()
        .frame()
        .tabs
        .into_iter()
        .find(|tab| tab.id == TabId(2))
        .unwrap()
        .pill
        .x
}

/// The middle tab of three, just past the drag threshold at time zero of the replay.
fn grabbed_tab() -> (Session, f32) {
    let mut session = Session::default();
    session.set_bounds(
        Rect::new(80., 0., 920., 36.),
        Rect::new(4., 40., 992., 656.),
    );
    session.dispatch(Duration::ZERO, Action::NewTab);
    session.dispatch(Duration::ZERO, Action::NewTab);
    session.dispatch(Duration::ZERO, Action::GoToTab(1));
    let now = Duration::from_secs(2);
    assert!(!session.advance_to(now));
    let grab = tab_x(&session) + 20.;
    session.press_tab(now, TabId(2), grab - 5.);
    assert!(session.move_pointer(now, grab, 0.));
    assert_eq!(session.workspace().held_tab(), Some(TabId(2)));
    (session, grab)
}

#[test]
fn a_thrown_tab_keeps_its_direction_with_or_without_redraws() {
    let replay = |hz| {
        let (mut session, grab) = grabbed_tab();
        let start = session.time();
        let at = |ms| start + Duration::from_millis(ms);
        let mut display = Display::new(start, hz);
        let home = tab_x(&session);
        display.before(&mut session, at(90));
        assert!(session.move_pointer(at(90), grab + 24., 0.));
        display.before(&mut session, at(95));
        let held = tab_x(&session);
        assert_eq!(held, home + 24.);
        assert!(session.release_pointer(at(95), grab + 24., 0.));
        assert_eq!(session.time(), at(95));
        assert_eq!(tab_x(&session), held);
        display.before(&mut session, at(100));
        session.advance_to(at(100));
        let x = tab_x(&session);
        assert!(x > held, "{hz} Hz moved from {held} to {x}");
        assert!(!session.advance_to(at(2_000)));
        assert_eq!(tab_x(&session), home);
        assert_eq!(session.workspace().active_tab(), TabId(2));
        x
    };
    let no_redraw = replay(0);
    for hz in RATES {
        let x = replay(hz);
        assert!((x - no_redraw).abs() < 0.01, "{hz} Hz: {x} vs {no_redraw}");
    }
}

#[test]
fn a_hold_can_stop_requesting_frames_and_release_without_a_throw() {
    for redraw in [false, true] {
        let (mut session, grab) = grabbed_tab();
        let start = session.time();
        let at = |ms| start + Duration::from_millis(ms);
        session.move_pointer(at(20), grab + 50., 0.);
        let held = tab_x(&session);
        if redraw {
            assert!(!session.advance_to(at(1_000)));
            assert_eq!(session.workspace().held_tab(), Some(TabId(2)));
        }
        session.release_pointer(at(1_100), grab + 50., 0.);
        assert_eq!(tab_x(&session), held);
        session.advance_to(at(1_105));
        assert!(tab_x(&session) < held);
    }
}

#[test]
fn tied_and_late_samples_move_in_order_without_fabricating_speed() {
    let (mut session, grab) = grabbed_tab();
    let now = session.time();
    session.move_pointer(now, grab + 10., 0.);
    session.move_pointer(Duration::ZERO, grab + 20., 0.);
    assert_eq!(tab_x(&session), grab);
    session.release_pointer(now, grab + 30., 0.);
    assert_eq!(session.time(), now);
    let held = tab_x(&session);
    assert_eq!(held, grab + 10.);
    session.advance_to(now + Duration::from_millis(5));
    assert!(tab_x(&session) < held);
}

#[test]
fn a_tied_release_keeps_the_last_speed_and_fast_samples_are_limited() {
    let throw = |dx: f32, ms| {
        let (mut session, grab) = grabbed_tab();
        let at = session.time() + Duration::from_millis(ms);
        session.move_pointer(at, grab + dx, 0.);
        session.release_pointer(at, grab + dx, 0.);
        let held = tab_x(&session);
        session.advance_to(at + Duration::from_millis(5));
        tab_x(&session) - held
    };
    for dx in [-50_f32, 50.] {
        let quick = throw(dx, 20);
        let slow = throw(dx, 100);
        assert!(quick * dx > 0. && quick.abs() > slow.abs());
        // At 50,000 points a second, a one-ms sample must not launch the tab across the bar.
        assert!(throw(dx, 1).abs() < 1.);
    }
}

#[test]
fn button_up_can_cross_a_neighbor_even_if_the_window_missed_the_last_move() {
    let (mut session, grab) = grabbed_tab();
    let home = tab_x(&session);
    let destination = session.workspace().frame().tabs[2].pill.x;
    let dx = destination - home + 16.;
    let focused = session.workspace().focused_pane();
    let at = session.time() + Duration::from_millis(80);
    assert!(session.release_pointer(at, grab + dx, 0.));
    assert_eq!(tab_x(&session), home + dx);
    assert_eq!(
        session.workspace().tab_ids(),
        [TabId(1), TabId(3), TabId(2)]
    );
    assert_eq!(session.workspace().held_tab(), None);
    session.advance_to(at + Duration::from_millis(5));
    assert!(tab_x(&session) > home + dx);
    session.finish_animations();
    assert!(!session.advance_to(session.time()));
    assert_eq!(tab_x(&session), destination);
    assert_eq!(session.workspace().focused_pane(), focused);
}

#[test]
fn a_missed_release_ends_the_drag_at_the_last_held_position() {
    for new_press in [false, true] {
        let (mut session, grab) = grabbed_tab();
        let at = session.time() + Duration::from_millis(20);
        session.move_pointer(at, grab + 50., 0.);
        let held = tab_x(&session);
        if new_press {
            session.press_pane(at, session.workspace().focused_pane());
        } else {
            assert!(session.cancel_pointer(at));
        }
        assert!(!session.has_pointer_capture());
        assert_eq!(session.workspace().held_tab(), None);
        assert!(!session.move_pointer(at, 999., 0.));
        assert!(!session.release_pointer(at, 999., 0.));
        assert_eq!(tab_x(&session), held);
        session.advance_to(at + Duration::from_millis(5));
        assert!(tab_x(&session) < held);
    }
}

#[test]
fn closing_the_held_tab_drops_capture_but_switching_tabs_preserves_it() {
    let (mut session, grab) = grabbed_tab();
    let at = session.time() + Duration::from_millis(20);
    session.dispatch(at, NEXT);
    assert_eq!(session.workspace().active_tab(), TabId(3));
    assert!(session.move_pointer(at, grab - 50., 0.));
    assert_eq!(session.workspace().held_tab(), Some(TabId(2)));
    assert_eq!(session.workspace().active_tab(), TabId(3));
    session.dispatch(at, Action::GoToTab(1));
    session.dispatch(at, Action::CloseTab);
    assert!(!session.has_pointer_capture());
    assert_eq!(session.workspace().held_tab(), None);
    assert!(!session.move_pointer(at, 999., 0.));
    assert_eq!(session.workspace().tab_ids(), [TabId(1), TabId(3)]);
}
