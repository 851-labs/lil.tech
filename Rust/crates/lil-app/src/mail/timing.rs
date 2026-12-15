//! Compare CPU scene construction at changing and fixed widths.
//! Run with `cargo test --release -p lil-app mail_resize_cost -- --ignored --nocapture`.

use lil_mail::pane::Mail;
use lil_scene::{Rect, Scene};
use lil_session::Session;
use std::time::Duration;
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "local timing, no performance thresholds"]
fn mail_resize_cost() {
    fn stats(label: &str, mut ns: Vec<u128>) {
        assert!(!ns.is_empty(), "no measurements for {label}");
        ns.sort_unstable();
        let us = |p: usize| ns[(ns.len() * p).div_ceil(100) - 1] as f64 / 1000.;
        eprintln!(
            "{label} n={} median={:.3} µs p95={:.3} µs",
            ns.len(),
            us(50),
            us(95)
        );
    }
    let (mut same, mut reflow, mut layout, mut focus) = (vec![], vec![], vec![], vec![]);
    let mut widths = vec![];
    let mut changes = 0;
    // Use the same pane area the window provides at 1040 × 680 points.
    let mut session = Session::default();
    let (bar, area) = crate::viewport::bounds(1040., 680.);
    session.set_bounds(bar, area);
    let inbox = session.selection().focused_pane;
    let mut mail = Mail::new(None);
    let frame_time = Duration::from_secs_f64(1. / 120.);
    let bounds = |session: &Session| {
        session.workspace().frame().tabs[0]
            .content
            .as_ref()
            .unwrap()
            .panes
            .iter()
            .find(|pane| pane.id == inbox)
            .expect("the inbox stays open throughout the test")
            .rect
            .inset(3.)
    };
    let draw = |mail: &mut Mail, rect, focused| {
        let mut scene = Scene::new(Rect::new(0., 0., 1040., 680.));
        mail.draw(&mut scene, rect, 1., focused);
        scene
    };
    draw(&mut mail, bounds(&session), true);
    let bytes = mail.message_layout().unwrap().text().len();
    let width_of = |mail: &Mail| mail.message_layout().unwrap().lines()[0].bounds.w;
    let breaks = |m: &Mail| {
        m.message_layout()
            .unwrap()
            .lines()
            .iter()
            .map(|l| l.bytes.end)
            .collect::<Vec<_>>()
    };
    let mut ends = breaks(&mail);
    let mut apply = |cmd: &str, measure: bool| {
        let at = session.time();
        assert!(lil_session::control::handle(&mut session, at, cmd).redraw);
        let (mut draws, mut rebuilt, mut moved) = (0, 0, 0);
        loop {
            let more = session.advance_to(session.time() + frame_time);
            let rect = bounds(&session);
            let focused = session.selection().focused_pane == inbox;
            let before = width_of(&mail);
            let t = Instant::now();
            let scene = black_box(draw(&mut mail, rect, focused));
            let dt = t.elapsed().as_nanos();
            let width = width_of(&mail);
            // The second draw reuses the layout from the first at the same instant.
            let t = Instant::now();
            let repeat = black_box(draw(&mut mail, rect, focused));
            let cached = t.elapsed().as_nanos();
            assert_eq!(scene, repeat);
            draws += 1;
            assert!(draws < 240 && width > 0.);
            if width != before {
                rebuilt += 1;
                let next = breaks(&mail);
                moved += usize::from(ends != next);
                ends = next;
                if measure {
                    reflow.push(dt);
                    same.push(cached);
                    widths.push(width);
                }
            } else if measure && cmd.starts_with("pane select") {
                focus.push(dt);
            }
            if !more {
                break;
            }
        }
        assert!(!session.advance_to(session.time() + frame_time));
        if measure {
            changes += moved;
        } else {
            eprintln!("{cmd}: {draws} draws, {rebuilt} width changes, {moved} changed wraps");
        }
    };
    apply("pane split right", false);
    // Warm the font and paragraph caches with a full cycle first.
    for run in 0..=10 {
        for cmd in [
            "pane resize left",
            "pane resize right",
            "pane select 1",
            "pane zoom",
            "pane zoom",
            "pane select 2",
        ] {
            apply(cmd, run != 0);
        }
    }
    // Time layout separately using exactly the same sequence of widths.
    for w in widths {
        let t = Instant::now();
        let text = black_box(mail.measure_message(w).unwrap());
        layout.push(t.elapsed().as_nanos());
        black_box(text);
    }
    eprintln!("{bytes} bytes, {changes} frames changed wrapping");
    stats("Repeat at same width", same);
    stats("Focus only", focus);
    stats("Changed width", reflow);
    stats("Paragraph::new", layout);
}
