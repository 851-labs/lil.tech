use lil_arrange::{Grid, Rect, Track::*, column, row};

#[test]
fn nest_a_toolbar_and_keep_fractional_weights() {
    let parent = Rect::new(2.25, 4.5, 220., 144.);
    let [bar, body] = column(parent, 4., [Fixed(36.), Weight(1.)]);
    assert_eq!(body, Rect::new(2.25, 44.5, 220., 104.));
    let [a, b, c, d] = row(
        bar,
        2.5,
        [Content(36.5), Weight(1.), Weight(3.), Fixed(16.)],
    );
    assert_eq!([a.w, b.w, c.w, d.w], [36.5, 40., 120., 16.]);
    assert_eq!(b.x, 41.25);
    assert_eq!(d.right(), parent.right());
    assert!(row(bar, 0., []).is_empty());
    let [start] = column(body, 5., [Fixed(24.)]);
    assert_eq!(start.h, 24.);
}

#[test]
fn overflow_respects_priority_groups_and_never_needs_a_negative_gap() {
    let size = Rect::new(0., 0., 100., 10.);
    let result = row(
        size,
        8.,
        [Content(60.), Fixed(40.), Content(30.), Weight(2.)],
    );
    assert_eq!(result.map(|r| r.w), [40., 40., 20., 0.]);
    let result = row(
        size,
        8.,
        [Weight(1.), Fixed(80.), Fixed(120.), Content(35.)],
    );
    assert_eq!(result.map(|r| r.w), [0., 40., 60., 0.]);
    let result = row(size, 20., [Fixed(48.), Content(42.)]);
    assert_eq!(result[1].x, 58.);
    let result = row(size, -4., [Weight(f32::MAX); 2]);
    assert_eq!(result.map(|r| r.w), [50., 50.]);
    assert!(result[1].contains(50., 2.) && !result[0].contains(50., 2.));
}

#[test]
fn settings_rows_align_across_mixed_tracks_and_spans() {
    let bounds = Rect::new(-10., 6., 312., 120.);
    let grid = Grid::new(
        bounds,
        &[Content(85.5), Weight(1.)],
        &[Fixed(28.), Fixed(36.), Weight(1.)],
        10.,
        8.,
    );
    assert_eq!(grid.cell(1, 0), Some(Rect::new(85.5, 6., 216.5, 28.)));
    assert_eq!(grid.span(0, 1, 2, 2), Some(Rect::new(-10., 42., 312., 84.)));
    assert_eq!(grid.span(0, 0, 2, 3), Some(bounds));
}

#[test]
fn invalid_spans_return_none_even_when_the_index_would_wrap() {
    let bounds = Rect::new(0., 0., 100., 80.);
    for grid in [
        Grid::new(bounds, &[Weight(1.); 3], &[Weight(1.); 2], 0., 0.),
        Grid::uniform(bounds, 3, 2, 0.),
    ] {
        assert_eq!(grid.cell(3, 1), None);
        assert_eq!(grid.cell(1, 2), None);
        assert_eq!(grid.span(0, 1, 0, 1), None);
        assert_eq!(grid.span(1, 1, 2, 0), None);
        assert_eq!(grid.span(1, 1, 2, 2), None);
        assert_eq!(grid.span(usize::MAX, 0, 2, 1), None);
        assert_eq!(grid.span(0, 1, 1, usize::MAX), None);
    }
    assert_eq!(Grid::uniform(bounds, 0, 1, 5.).cell(0, 0), None);
    assert_eq!(Grid::new(bounds, &[], &[], 1., 1.).cell(0, 0), None);
    let large = Grid::uniform(bounds, usize::MAX, usize::MAX, 1.);
    assert_eq!(large.span(0, 0, usize::MAX, usize::MAX), Some(bounds));
}

fn inside(parent: Rect, r: Rect) {
    assert!(r.components().iter().all(|n| n.is_finite()));
    assert!(
        r.w >= 0. && r.h >= 0. && r.x >= parent.x && r.y >= parent.y,
        "{r:?} within {parent:?}"
    );
    assert!(
        r.right() <= parent.right() && r.bottom() <= parent.bottom(),
        "{r:?} within {parent:?}"
    );
}

#[test]
fn a_wide_bottom_key_never_overlaps_its_neighbors() {
    for w in [0., 0.125, 7., 29.75, 51., 320., 1201.25] {
        for h in [0., 0.25, 6.875, 29., 480.] {
            let bounds = Rect::new(-1.5, 1.25, w, h);
            let grid = Grid::uniform(bounds, 4, 5, 8.);
            let mut buttons = vec![];
            for y in 0..5 {
                for x in 0..4 {
                    if y == 4 && x == 1 {
                        continue;
                    }
                    let width = if y == 4 && x == 0 { 2 } else { 1 };
                    let rect = grid.span(x, y, width, 1).unwrap();
                    inside(bounds, rect);
                    if w * h > 0. {
                        assert!(rect.w > 0. && rect.h > 0.);
                    }
                    for &other in &buttons {
                        assert_eq!(rect.intersection(other), None);
                    }
                    buttons.push(rect);
                }
            }
            assert_eq!(buttons.len(), 19);
            let (first, second, below) = (buttons[0], buttons[1], buttons[4]);
            let gap = second.x - first.right();
            assert!((gap - (below.y - first.bottom())).abs() < 0.0001);
            assert!((buttons[16].w - 2. * first.w - gap).abs() < 0.0001);
        }
    }
}

#[test]
fn no_overlap_even_around_zero_and_at_large_finite_coordinates() {
    for x in [
        -f32::MAX,
        -620.45,
        -45.9,
        -0.001,
        0.,
        1.125,
        81234.,
        f32::MAX,
    ] {
        for width in [0., 1.6, 44.9, 99.999, 794.32, 1e10, f32::MAX] {
            let bounds = Rect::new(x, 0., width, 100.);
            let all = row(
                bounds,
                0.,
                [Weight(1.), Weight(2.3), Weight(3.8), Weight(7.1)],
            );
            for r in all {
                inside(bounds, r);
            }
            for pair in all.windows(2) {
                assert!(pair[0].right() <= pair[1].x);
            }
        }
    }
}

#[test]
fn invalid_lengths_are_zero() {
    let bounds = Rect::new(f32::NAN, f32::INFINITY, 64., -1.);
    let cells = row(
        bounds,
        f32::NAN,
        [
            Weight(f32::NAN),
            Content(-2.),
            Fixed(f32::INFINITY),
            Weight(1.),
        ],
    );
    assert_eq!(cells.map(|r| r.w), [0., 0., 0., 64.]);
    assert_eq!(cells[3], Rect::new(0., 0., 64., 0.));
}
