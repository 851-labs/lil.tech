use lil_arrange::{Rect, VirtualList};

#[test]
fn count_partial_rows_and_clip_input_to_the_viewport() {
    let bounds = Rect::new(-4., 12.5, 110., 50.);
    let mut list = VirtualList::new(bounds, 16, 12.5);
    assert_eq!(list.visible(0), 0..4);
    assert_eq!(list.visible(2), 0..6);
    assert!(list.set_offset(25.));
    assert_eq!(list.visible(0), 2..6);
    assert_eq!(list.hit_test(-4., 12.5), Some(2));
    assert_eq!(list.hit_test(-4., 25.), Some(3));
    assert_eq!(list.hit_test(0., 12.49), None);
    assert_eq!(list.hit_test(0., 62.5), None);
    assert_eq!(list.hit_test(bounds.right(), 12.5), None);
    assert!(list.scroll_by(0.125));
    assert_eq!(list.visible(0), 2..7);
    assert_eq!(list.visible(1), 1..8);
    assert_eq!(list.row(2), Some(Rect::new(-4., 12.375, 110., 12.5)));
    assert_eq!(list.hit_test(0., 62.4), Some(6));
}

#[test]
fn jump_to_the_last_of_a_hundred_thousand_and_keep_small_deltas() {
    let mut list = VirtualList::new(Rect::new(10., 100., 200., 90.), 100_000, 22.5);
    assert!(list.reveal(99_999));
    assert_eq!(list.offset(), 2_249_910.);
    assert_eq!(list.visible(0), 99_996..100_000);
    assert_eq!(list.visible(2), 99_994..100_000);
    assert_eq!(list.visible(usize::MAX), 0..100_000);
    assert_eq!(list.row(99_999).unwrap().bottom(), 190.);
    assert!(!list.scroll_by(12.));
    assert!(list.scroll_by(-0.03125));
    assert_eq!(list.visible(0), 99_995..100_000);
    assert_eq!(list.row(99_996).unwrap().y, 100.03125);
    assert_eq!(list.hit_test(10., 100.), Some(99_995));
    assert_eq!(list.hit_test(10., 100.03125), Some(99_996));
    assert!(list.reveal(0));
    assert!(!list.scroll_by(-1.));
}

#[test]
fn revealing_a_row_moves_the_minimum_distance_both_ways() {
    let mut list = VirtualList::new(Rect::new(0., 0., 100., 47.), 25, 20.);
    assert!(!list.reveal(1));
    assert!(list.reveal(2));
    assert_eq!(list.offset(), 13.);
    assert!(!list.reveal(2));
    assert!(list.reveal(6));
    assert_eq!(list.offset(), 93.);
    assert!(list.reveal(4));
    assert_eq!(list.offset(), 80.);
    assert!(!list.reveal(25));
    assert_eq!(list.offset(), 80.);
    list.resize(Rect::new(0., 0., 32., 8.));
    assert!(list.reveal(10));
    assert_eq!(list.offset(), 200.);
    assert!(!list.reveal(10));
}

#[test]
fn resizing_and_deleting_clamp_offsets_and_overscan() {
    let mut list = VirtualList::new(Rect::new(0., 0., 90., 20.), 10, 10.);
    list.set_offset(f64::MAX);
    assert_eq!(list.offset(), 80.);
    list.resize(Rect::new(3., 7., 90., 35.));
    assert_eq!(list.offset(), 65.);
    assert_eq!(list.visible(0), 6..10);
    assert_eq!(list.row(6).unwrap().y, 2.);
    list.set_count(5);
    assert_eq!(list.offset(), 15.);
    assert_eq!(list.visible(1), 0..5);
    list.set_count(0);
    assert_eq!(list.offset(), 0.);
    assert_eq!(list.visible(100), 0..0);
    assert_eq!(list.hit_test(10., 10.), None);
    list.set_count(2);
    assert_eq!(list.visible(0), 0..2);
    assert!(!list.reveal(1));
}

#[test]
fn empty_invalid_and_out_of_range_inputs_are_safe() {
    let bounds = Rect::new(5., -1., 120., 50.);
    for h in [f32::NAN, f32::INFINITY, 0., -10.] {
        let mut list = VirtualList::new(bounds, 10, h);
        assert!(list.visible(1).is_empty());
        assert!(list.row(0).is_none());
        assert!(!list.reveal(1));
        assert_eq!(list.hit_test(6., 0.), None);
    }
    let mut list = VirtualList::new(bounds, 10, 12.);
    assert!(list.set_offset(17.));
    for change in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!list.set_offset(change));
        assert!(!list.scroll_by(change));
    }
    assert_eq!(list.offset(), 17.);
    assert_eq!(list.row(usize::MAX), None);
    assert!(!list.reveal(usize::MAX));
    for (w, h) in [(0., 80.), (50., 0.), (f32::NAN, 60.)] {
        list.resize(Rect::new(5., 1., w, h));
        assert_eq!(list.visible(usize::MAX), 0..0);
        assert!(!list.reveal(2));
        assert_eq!(list.hit_test(5., 1.), None);
    }
}

#[test]
fn fractional_visibility_and_hits_match_clipped_rows() {
    let viewport = Rect::new(3.5, -9.75, 137.25, 65.5);
    for height in [5.25, 11.7, 16.125, 27.8] {
        let mut list = VirtualList::new(viewport, 80, height);
        for offset in [0., 0.375, 9.75, 24.125, 78.0625, 503.25, 10000.] {
            list.set_offset(offset);
            let clipped =
                (0..80).filter(|&i| viewport.intersection(list.row(i).unwrap()).is_some());
            assert!(list.visible(0).eq(clipped));
            for i in list.visible(0) {
                let top = list.row(i).unwrap().y.max(viewport.y);
                assert_eq!(list.hit_test(viewport.x, top), Some(i));
            }
        }
    }
}

#[test]
fn translating_a_viewport_does_not_add_a_row_on_its_bottom_edge() {
    let mut list = VirtualList::new(Rect::new(0., 0., 320., 96.), 100_000, 24.);
    list.set_offset(48.);
    for y in [32.411_766, 32.470_59, 32.529_41, 32.588_234, 92.7] {
        let bounds = Rect::new(0., y, 320., 96.);
        list.resize(bounds);
        assert_eq!(list.visible(0), 2..6);
        assert_eq!(list.max_offset(), 2_399_904.);
        assert_eq!(list.row(6).unwrap().y, bounds.bottom());
        assert_eq!(list.hit_test(0., bounds.bottom()), None);
    }
}
