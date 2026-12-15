#![cfg(target_os = "macos")]
use lil_macos::{Paragraph, Renderer};
use lil_scene::{Align, Color, Rect, Scene};
#[test]
fn verify_reflow_matches_metal() {
    let text = "Please review it.";
    let word = 7..13;
    let make = |width| Paragraph::new(text, width, 16., false, 22.).unwrap();
    let width = make(500.).range_bounds(0..word.end)[0].right().ceil();
    let mut renderer = Renderer::new().unwrap();
    let mut prepared = Paragraph::prepare(text, 16., false, 22.).unwrap();
    for width in [width - 1., width] {
        let paragraph = prepared.layout(width).unwrap();
        assert_eq!(paragraph.lines(), make(width).lines());
        let word_rect = paragraph.range_bounds(word.clone())[0];
        let mut scene = Scene::new(Rect::new(0., 0., width + 24., paragraph.height() + 16.));
        for line in paragraph.lines() {
            scene.text(
                line.bounds.translated(12., 8.),
                &text[line.bytes.clone()],
                16.,
                Color::rgb(0xffffff),
                false,
                Align::Left,
            );
        }
        for scale in [1., 2.] {
            let image = renderer.offscreen(&scene, scale).unwrap();
            let mut ink = 0;
            let mut misses = 0;
            for (i, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
                if pixel[3] < 80 {
                    continue;
                }
                let x = ((i as u32 % image.width) as f32 + 0.5) / scale - 12.;
                let y = ((i as u32 / image.width) as f32 + 0.5) / scale - 8.;
                if word_rect.contains(x, y) {
                    ink += 1;
                    let at = paragraph.hit_test(x, y).unwrap();
                    if !(word.start..=word.end).contains(&at) {
                        misses += 1;
                    }
                }
            }
            eprintln!(
                "width={width}pt @ {scale}x, word={word_rect:?}, {ink} ink samples and {misses} misses"
            );
            assert!(ink > 100);
            assert_eq!(misses, 0);
        }
    }
}
