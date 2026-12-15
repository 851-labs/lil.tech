use std::time::Duration;

use lil_layout::{Direction, PaneId, Rect, TabId};
use lil_session::{Action, Session, control::execute};

#[test]
fn every_advertised_argument_parses_and_has_matching_effects() {
    use lil_session::catalog::{Argument, OPERATIONS, parse};
    let mut verbs = std::collections::HashSet::new();
    for op in OPERATIONS {
        assert!(verbs.insert(op.verb));
        assert_eq!(op.destructive(), op.verb.ends_with(" close"));
        let arguments: &[&str] = match op.argument() {
            Argument::None => &[""],
            Argument::Id => &["1"],
            Argument::Direction(choices) => choices,
        };
        for arg in arguments {
            let line = format!("{} {arg}", op.verb);
            assert!(parse(&line).is_some(), "{line}");
            let reply = lil_session::control::handle(&mut session(), Duration::ZERO, &line);
            assert!(reply.json.starts_with(r#"{"ok":true,"#));
            assert_eq!(reply.redraw, !op.read_only(), "{line}");
        }
        assert!(parse(&format!("{} bogus", op.verb)).is_none());
    }
}

fn session() -> Session {
    let mut session = Session::default();
    session.set_bounds(Rect::new(0., 0., 960., 40.), Rect::new(0., 40., 960., 640.));
    session
}

#[test]
fn tab_ids_survive_reorder_and_expire_as_soon_as_close_starts() {
    let mut s = session();
    let first =
        r#"{"ok":true,"tabs":[1],"active_tab":1,"focused_pane":1,"panes":[1],"zoomed":false}"#;
    let at = Duration::from_secs(2);
    assert_eq!(execute(&mut s, at, "list\r\n"), first);
    assert_eq!(s.time(), Duration::ZERO);
    execute(&mut s, at, "tab new");
    execute(&mut s, at, "pane split down");
    execute(&mut s, at, "tab move left");
    execute(&mut s, at, "tab select 1");
    assert_eq!(s.selection().active_tab, TabId(1));
    assert_eq!(
        execute(&mut s, at, "tab select 2"),
        r#"{"ok":true,"tabs":[2,1],"active_tab":2,"focused_pane":3,"panes":[2,3],"zoomed":false}"#
    );

    let close = at + Duration::from_secs(2);
    assert_eq!(execute(&mut s, close, "tab close"), first);
    let during = close + Duration::from_millis(65);
    assert_eq!(
        execute(&mut s, during, "tab select 2"),
        r#"{"ok":false,"error":"tab_gone","message":"tab 2 is not open in this workspace"}"#
    );
    assert_eq!(s.time(), during);
    assert!(
        s.workspace()
            .frame()
            .tabs
            .iter()
            .any(|t| t.id == TabId(2) && t.presence > 0.)
    );
    assert_eq!(
        execute(&mut s, close + Duration::from_secs(5), "status"),
        first
    );
    assert_eq!(s.time(), during);
}

fn rectangles(s: &Session) -> Vec<(PaneId, Rect)> {
    let frame = s.workspace().frame();
    frame.tabs[0]
        .content
        .as_ref()
        .unwrap()
        .panes
        .iter()
        .map(|p| (p.id, p.rect))
        .collect()
}

#[test]
fn every_split_matches_the_shortcut_during_motion_and_at_rest() {
    for (word, direction) in [
        ("up", Direction::Up),
        ("down", Direction::Down),
        ("left", Direction::Left),
        ("right", Direction::Right),
    ] {
        let mut command = session();
        let mut shortcut = session();
        let at = Duration::from_millis(80);
        execute(&mut command, at, &format!("pane split {word}"));
        shortcut.dispatch(at, Action::Split(direction));
        assert_eq!(command.time(), at);
        assert_eq!(command.selection(), shortcut.selection());
        for ms in [65, 2000] {
            let time = at + Duration::from_millis(ms);
            command.advance_to(time);
            shortcut.advance_to(time);
            assert_eq!(
                rectangles(&command),
                rectangles(&shortcut),
                "{word} at {ms} ms"
            );
        }
    }
}

#[test]
fn reject_bad_input_before_ticking_or_dispatching() {
    let mut s = session();
    let before = execute(&mut s, Duration::ZERO, "status");
    for line in [
        "",
        "tab",
        "tab select 4294967296",
        "tab select +1",
        "tab select -1",
        "pane select 0",
        "tab select 0",
        "tab new extra",
        "pane split",
        "pane split bottom",
        "pane split down extra",
        "tab\nnew",
        "tab new\r\nstatus",
        "pane close\n\n",
        "send text",
        "\"\\\0",
    ] {
        let result = execute(&mut s, Duration::from_secs(1), line);
        assert!(
            result.starts_with(r#"{"ok":false,"error":"invalid_command","#),
            "{line:?}"
        );
        assert_eq!(s.time(), Duration::ZERO);
        assert_eq!(execute(&mut s, Duration::ZERO, "list"), before);
    }
}

#[test]
fn check_a_split_before_the_new_pane_is_visible() {
    let mut s = session();
    let at = Duration::ZERO;
    execute(&mut s, at, "pane split down");
    let before = execute(&mut s, at, "layout");
    assert!(before.contains(r#""layout":[{"id":1,"x":4,"y":44,"width":952,"height":312},{"id":2,"x":4,"y":364,"width":952,"height":312}]"#));
    s.finish_animations();
    assert_eq!(before, execute(&mut s, at, "layout"));
    assert_eq!(rectangles(&s), s.workspace().settled_panes());
    execute(&mut s, at, "pane select 1");
    assert_eq!(s.selection().focused_pane, PaneId(1));
    execute(&mut s, at, "pane zoom");
    assert_eq!(
        s.workspace().settled_panes(),
        [(PaneId(1), Rect::new(4., 44., 952., 632.))]
    );
    execute(&mut s, at, "pane close");
    assert!(execute(&mut s, at, "pane select 1").contains("pane_gone"));
}
