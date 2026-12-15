#![cfg(target_os = "macos")]

use lil_macos::Paragraph;
use lil_scene::{Align, Color, Command, Rect, Scene};

fn layout(text: &str, width: f32) -> Paragraph {
    Paragraph::new(text, width, 16., false, 22.).unwrap()
}

#[test]
fn one_point_moves_a_word_without_changing_the_line_count() {
    let text = "Please review it.";
    let word = "Please ".len().."Please review".len();
    // Measure the wrap boundary so this also works when the system font changes.
    let width = layout(text, 500.).range_bounds(0..word.end)[0]
        .right()
        .ceil();
    let mut prepared = Paragraph::prepare(text, 16., false, 22.).unwrap();
    let narrow = prepared.layout(width - 1.).unwrap();
    let wide = prepared.layout(width).unwrap();
    assert_eq!(narrow.lines(), layout(text, width - 1.).lines());
    assert_eq!(wide.lines(), layout(text, width).lines());
    assert_eq!(narrow.lines().len(), 2);
    assert_eq!(wide.lines().len(), 2);
    for (paragraph, row) in [(&narrow, 1), (&wide, 0)] {
        let rect = paragraph.range_bounds(word.clone())[0];
        assert_eq!(rect.y, paragraph.lines()[row].bounds.y);
        let hit = paragraph
            .hit_test(rect.x + 0.5 * rect.w, rect.y + 11.)
            .unwrap();
        assert!(word.contains(&hit));
        assert_eq!(paragraph.height(), 44.);
    }
    let old = narrow.range_bounds(word.clone())[0];
    assert!(!word.contains(&wide.hit_test(old.x + 0.5 * old.w, old.y + 11.).unwrap()));
}

#[test]
fn hit_testing_and_highlights_use_byte_offsets_even_after_surrogate_pairs() {
    let text = "👩🏽‍💻e\u{301}🎉次";
    let paragraph = layout(text, 200.);
    let mut start = 0;
    for cluster in ["👩🏽‍💻", "e\u{301}", "🎉", "次"] {
        let end = start + cluster.len();
        let bounds = paragraph.range_bounds(start..end)[0];
        assert_eq!(paragraph.hit_test(bounds.x + 0.1, 8.), Some(start));
        assert_eq!(paragraph.hit_test(bounds.right() - 0.1, 8.), Some(end));
        start = end;
    }
    assert_eq!(paragraph.hit_test(199., 10.), Some(text.len()));
    assert!(paragraph.range_bounds(1..3).is_empty());
    assert!(paragraph.range_bounds(0..text.len() + 1).is_empty());
}

#[test]
fn narrow_lines_keep_whole_clusters_and_explicit_breaks() {
    let paragraph = layout("a\u{301}👩🏽‍💻\n\nA\r\nB\rC\u{2028}", 0.5);
    let lines = paragraph
        .lines()
        .iter()
        .map(|line| &paragraph.text()[line.bytes.clone()])
        .collect::<Vec<_>>();
    assert_eq!(lines, ["a\u{301}", "👩🏽‍💻", "", "A", "B", "C", ""]);
    for line in paragraph.lines() {
        assert_eq!(
            paragraph.hit_test(0., line.bounds.y),
            Some(line.bytes.start)
        );
    }
    let all = paragraph.range_bounds(0..paragraph.text().len());
    assert_eq!(all.len(), 5);
    assert!(all.iter().all(|r| r.w == 0.5));
}

#[test]
fn draw_and_click_the_same_owned_lines() {
    let paragraph = layout(&String::from("First\r\n\nSecond"), 160.);
    let mut scene = Scene::new(Rect::new(0., 0., 240., 240.));
    for line in paragraph.lines() {
        scene.text(
            line.bounds.translated(12., 8.),
            &paragraph.text()[line.bytes.clone()],
            16.,
            Color::rgb(0),
            false,
            Align::Left,
        );
    }
    assert_eq!(scene.commands().len(), 2);
    let Command::Text(second) = &scene.commands()[1] else {
        panic!()
    };
    assert_eq!(second.text, "Second");
    assert_eq!(paragraph.hit_test(0., second.bounds.y - 8.), Some(8));
    assert_eq!(paragraph.hit_test(0., 22.), Some(7));
    assert!(paragraph.range_bounds(5..8).is_empty());
    assert_eq!(paragraph.hit_test(160., 0.), None);
    assert_eq!(paragraph.hit_test(0., 66.), None);
    assert_eq!(layout("", 160.).hit_test(0., 0.), Some(0));
}

#[test]
fn invalid_dimensions_are_rejected() {
    let mut prepared = Paragraph::prepare("x", 16., false, 20.).unwrap();
    let valid = prepared.layout(80.).unwrap();
    for v in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(Paragraph::prepare("x", v, false, 20.).is_none());
        assert!(Paragraph::prepare("x", 16., false, v).is_none());
        assert!(prepared.layout(v).is_none() && prepared.measure(v).is_none());
        let same = prepared.layout(80.).unwrap();
        assert!(std::ptr::eq(valid.lines(), same.lines()));
        assert!(Paragraph::new("x", v, 16., false, 20.).is_none());
        assert!(Paragraph::new("x", 80., v, false, 20.).is_none());
        assert!(Paragraph::new("x", 80., 16., false, v).is_none());
    }
}

#[test]
fn prepared_unicode_lines_highlights_and_hits_match_fresh_layouts() {
    for text in [
        "",
        "\r\n\n\u{2028}\u{2029}",
        "A\u{301}👩🏽‍💻\n\n次へ\r\n件名\rÉté\u{2028}",
        "美しい朝です。\nمرحبا بالعالم\nनमस्ते दुनिया\nDrag אבג 12\n🎉",
    ] {
        let mut prepared = Paragraph::prepare(text, 16., false, 22.).unwrap();
        for width in [180., 0.5, 11.25, 84., 180., 84.5] {
            let fresh = layout(text, width);
            assert_eq!(prepared.measure(width), Some(fresh.height()));
            let wrapped = prepared.layout(width).unwrap();
            assert_eq!(fresh.lines(), wrapped.lines());
            assert_eq!(
                wrapped.range_bounds(0..text.len()),
                fresh.range_bounds(0..text.len())
            );
            for line in wrapped.lines() {
                for x in [0., width * 0.5, width - 0.125] {
                    let y = line.bounds.y + 11.;
                    let at = wrapped.hit_test(x, y).unwrap();
                    assert_eq!(Some(at), fresh.hit_test(x, y));
                    assert!(text.is_char_boundary(at));
                    assert!((line.bytes.start..=line.bytes.end).contains(&at));
                }
            }
        }
    }
}

#[test]
fn snapshots_own_the_text_and_survive_later_widths() {
    let text = "A wide pane can become a narrow pane while the user keeps reading this line.";
    let narrow = {
        let mut prepared = Paragraph::prepare(&String::from(text), 16., true, 22.).unwrap();
        let old = prepared.layout(80.).unwrap();
        for i in 80..=480 {
            let w = i as f32;
            let new = prepared.layout(w).unwrap();
            let fresh = Paragraph::new(text, w, 16., true, 22.).unwrap();
            assert_eq!(fresh.lines(), new.lines());
            assert!(std::ptr::eq(old.text(), new.text()));
        }
        old
    };
    std::thread::spawn(move || {
        assert_eq!(narrow.text(), text);
        assert_eq!(narrow.hit_test(0., 1.), Some(0));
        assert_eq!(
            narrow.lines(),
            Paragraph::new(text, 80., 16., true, 22.).unwrap().lines()
        );
    })
    .join()
    .unwrap();
}

/// cargo test -p lil-macos --release --test paragraph reflow_cost -- --ignored --nocapture
#[test]
#[ignore = "local CPU timing, no performance thresholds"]
fn reflow_cost() {
    use std::{hint::black_box, time::Instant};
    const TEXT: &str = concat!(
        "Notes for Thursday\n\n",
        "Compare the short and long lines as the divider moves. A narrower view can send one word to the next line while leaving the height unchanged.\n\n",
        "Keep the current selection in sight when changing the width. Check the glyphs at the edge of the pane.\n\n",
        "日本語のメモ · café · 👩🏽‍💻",
    );
    let widths: Vec<_> = (160..=560)
        .cycle()
        .take(401 * 5)
        .map(|w| w as f32)
        .collect();
    let sample = |label: &str, draw: &mut dyn FnMut(f32) -> Paragraph| {
        let start = Instant::now();
        let count: usize = widths
            .iter()
            .map(|&w| black_box(draw(w)).lines().len())
            .sum();
        let us = start.elapsed().as_secs_f64() * 1e6 / widths.len() as f64;
        eprintln!("{label} over {} draws averaged {us:.3} µs", widths.len());
        count
    };
    let mut prepared = Paragraph::prepare(TEXT, 16., false, 22.).unwrap();
    prepared.layout(360.).unwrap();
    let fresh = sample("Fresh", &mut |w| layout(TEXT, w));
    let wrapped = sample("Prepared at changing widths", &mut |w| {
        prepared.layout(w).unwrap()
    });
    assert_eq!(fresh, wrapped);
    prepared.layout(360.).unwrap();
    sample("Identical width", &mut |_| prepared.layout(360.).unwrap());
}
