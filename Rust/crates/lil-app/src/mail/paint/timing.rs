//! Compare CPU scene construction at changing and fixed widths.
//! Run with `cargo test --release -p lil-app mail_resize_cost -- --ignored --nocapture`.

use super::*;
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
    let mut view = View::new(1040., 680., None);
    let mut mail = Mail::new(view.session.selection().focused_pane, None);
    mail.draw(&mut view, true);
    let body = MESSAGES_UI[mail.index()].body;
    let breaks = |m: &Mail| {
        m.paragraph
            .as_ref()
            .unwrap()
            .lines()
            .iter()
            .map(|l| l.bytes.end)
            .collect::<Vec<_>>()
    };
    let mut ends = breaks(&mail);
    let mut apply = |cmd: &str, measure: bool| {
        let at = view.session.time();
        assert!(lil_session::control::handle(&mut view.session, at, cmd).redraw);
        let (mut draws, mut rebuilt, mut moved) = (0, 0, 0);
        loop {
            let more = view.step(1. / 120.);
            let before = mail.targets.body.w;
            let t = Instant::now();
            let scene = black_box(mail.draw(&mut view, true));
            let dt = t.elapsed().as_nanos();
            let width = mail.targets.body.w;
            // The second draw reuses the layout from the first at the same instant.
            let t = Instant::now();
            let repeat = black_box(mail.draw(&mut view, true));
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
        assert!(!view.step(1. / 120.));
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
        let text = black_box(Paragraph::new(body, w, SIZE, false, LEADING).unwrap());
        layout.push(t.elapsed().as_nanos());
        black_box(text);
    }
    eprintln!("{} bytes, {changes} frames changed wrapping", body.len());
    stats("Repeat at same width", same);
    stats("Focus only", focus);
    stats("Changed width", reflow);
    stats("Paragraph::new", layout);
}
