#![cfg(target_os = "macos")]

use lil_macos::{Renderer, truncate_line};
use lil_scene::{Align, Color, Rect, Scene, TextOverflow};

#[test]
fn preserves_whole_names_and_distinguishes_invalid_width_from_no_room() {
    let name = "Tést 👩🏽‍💻 תָּו 文本";
    let fit = |text, width| truncate_line(text, width, 16., false).unwrap();
    assert_eq!(fit(name, 1024.), name);
    assert_eq!(fit("", 55.), "");
    assert_eq!(fit(name, 0.), "");
    assert_eq!(fit(name, 0.25), "");
    assert_eq!(fit("i", 8.), "i");
    assert_eq!(fit("👨‍👩‍👧‍👦 and family", 18.), "…");
    assert_eq!(fit("First\r\nSecond", 1024.), "First…");
    assert_eq!(fit("\u{2028}Second", 1024.), "…");
    for invalid in [-1., f32::NAN, f32::INFINITY] {
        assert!(truncate_line(name, invalid, 16., false).is_none());
        assert!(truncate_line(name, 80., invalid, false).is_none());
    }
    assert!(truncate_line(name, 80., 0., false).is_none());
}

#[test]
fn truncation_only_uses_complete_logical_clusters() {
    let clusters = [
        "שָׁ",
        "ל",
        "וֹ",
        "ם",
        "好",
        "👩🏽‍💻",
        "🇫🇷",
        "1️⃣",
        "e\u{301}",
        "👨‍👩‍👧‍👦",
        "क्ष",
        "🏳️‍🌈",
        "🦋",
    ];
    let name = clusters.concat();
    let mut ends = vec![0];
    for cluster in clusters {
        ends.push(ends.last().unwrap() + cluster.len());
    }
    for bold in [false, true] {
        let mut seen = vec![];
        for i in 1..=320 {
            let output = truncate_line(&name, i as f32 + 0.25, 16., bold).unwrap();
            if output == name || output.is_empty() {
                continue;
            }
            let prefix = output.strip_suffix('…').unwrap();
            assert!(
                name.starts_with(prefix) && ends.contains(&prefix.len()),
                "{output:?}"
            );
            if seen.last() != Some(&prefix.len()) {
                seen.push(prefix.len());
            }
        }
        assert!(seen.len() >= 9, "too few distinct prefixes: {seen:?}");
    }
}

#[test]
fn clipped_and_unclipped_renderings_match_at_the_cut_edge() {
    let mut renderer = Renderer::new().unwrap();
    let mut wide = Scene::new(Rect::new(0., 0., 480., 1500.));
    let mut fitted = wide.clone();
    let mut y = 0.;
    for name in [
        "שָׁלוֹם לקראת הפגישה הבאה",
        "今天的一些笔记与想法",
        "First e\u{301}dition 🇫🇷 👨‍👩‍👧‍👦 notes",
        "مرحبا بالعالم صباح الخير",
        "👩🏽‍💻 Prototype & design review",
    ] {
        for (width, bold) in [
            (16., false),
            (39., true),
            (88., false),
            (133., true),
            (430., false),
        ] {
            let size = if bold { 17. } else { 16. };
            let text = truncate_line(name, width, size, bold).unwrap();
            wide.text(
                Rect::new(4., y, 460., 50.),
                &text,
                size,
                Color::rgb(0xffffff),
                bold,
                Align::Left,
            );
            fitted.text_with_overflow(
                Rect::new(4., y, width, 50.),
                name,
                size,
                Color::rgb(0xffffff),
                bold,
                Align::Left,
                TextOverflow::Ellipsis,
            );
            y += 50.;
        }
    }
    for scale in [1., 2.] {
        let baseline = renderer.offscreen(&wide, scale).unwrap();
        let output = renderer.offscreen(&fitted, scale).unwrap();
        assert!(baseline.pixels.iter().any(|&v| v != 0));
        let first = baseline
            .pixels
            .iter()
            .zip(&output.pixels)
            .position(|(x, y)| x != y);
        assert_eq!(first, None, "clipped ink at {scale}×");
    }
}

#[test]
fn a_cluster_can_cross_the_initial_sample_boundary() {
    for offset in 110..132 {
        let prefix = format!("{}👨‍👩‍👧‍👦e\u{301}", "i".repeat(offset));
        let name = format!("{prefix}\ncontinued");
        let line = truncate_line(&name, 2048., 16., false).unwrap();
        assert_eq!(line, format!("{prefix}…"));
    }
}

#[test]
fn very_long_names_only_return_the_visible_prefix() {
    let padding = "\u{200b}".repeat(4096);
    let padded = format!("j{padding}𒁗more");
    let short = truncate_line(&padded, 16.25, 16., false).unwrap();
    assert!(short.ends_with('…') && padded.starts_with(short.trim_end_matches('…')));
    let name = "会議のメモ 👩🏽‍💻 ".repeat(4096);
    let shortened = truncate_line(&name, 210., 15., false).unwrap();
    assert_eq!(
        shortened,
        truncate_line(&name.repeat(2), 210., 15., false).unwrap()
    );
    assert!(shortened.starts_with("会議のメモ 👩🏽‍💻 ") && shortened.ends_with('…'));
}

/// cargo test -p lil-macos --release --test truncate cost -- --ignored --nocapture
#[test]
#[ignore = "local CPU timing, no performance thresholds"]
fn cost() {
    use std::{hint::black_box, time::Instant};
    for repeats in [1, 16, 256, 4096] {
        let name = "会議のメモ 👩🏽‍💻 ".repeat(repeats);
        let draw = |i| truncate_line(&name, 210. + (i % 8) as f32, 15., false).unwrap();
        black_box(draw(0));
        let count = if repeats < 100 { 1000 } else { 64 };
        let start = Instant::now();
        for i in 0..count {
            black_box(draw(i));
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / count as f64;
        eprintln!(
            "{} bytes, {count} truncations averaged {us:.2} µs",
            name.len()
        );
    }
}
