use std::time::Duration;

use lil_layout::{Rect, TabId};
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
