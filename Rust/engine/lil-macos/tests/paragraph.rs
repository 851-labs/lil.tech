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
    let narrow = layout(text, width - 1.);
    let wide = layout(text, width);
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
    for v in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(Paragraph::new("x", v, 16., false, 20.).is_none());
        assert!(Paragraph::new("x", 80., v, false, 20.).is_none());
        assert!(Paragraph::new("x", 80., 16., false, v).is_none());
    }
}
