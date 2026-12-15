#![cfg(target_os = "macos")]

use lil_macos::Renderer;
use lil_scene::{Color, Icon, Rect, Scene, Symbol, SymbolWeight};

#[test]
fn a_clipped_symbol_reuses_coverage_and_a_missing_one_uses_its_vector_fallback() {
    let mut renderer = Renderer::new().unwrap();
    let bounds = Rect::new(12., 8., 32., 32.);
    let glyph = Symbol::new("gearshape.fill").weight(SymbolWeight::Semibold);
    let mut full = Scene::new(bounds);
    full.symbol(glyph.clone(), bounds, Color::rgb(0xff0000));
    let mut half = Scene::new(bounds);
    half.with_clip(Rect { w: 16., ..bounds }, |s| {
        s.symbol(glyph, bounds, Color::rgb(0x0000ff));
    });
    let mut missing = Scene::new(bounds);
    missing.symbol(
        Symbol::new("lil.unknown.glyph").fallback(Icon::Folder),
        bounds,
        Color::rgb(0xffffff),
    );
    let mut fallback = Scene::new(bounds);
    fallback.icon(Icon::Folder, bounds, Color::rgb(0xffffff));
    for scale in [1., 2., 1.] {
        let red = renderer.offscreen(&full, scale).unwrap();
        let blue = renderer.offscreen(&half, scale).unwrap();
        assert!(red.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 128));
        for (i, (r, b)) in red
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(blue.pixels.as_chunks::<4>().0.iter())
            .enumerate()
        {
            let covered = (i as u32 % red.width) < red.width / 2;
            let a = if covered { r[3] } else { 0 };
            assert_eq!(*r, [0, 0, r[3], r[3]]);
            assert_eq!(*b, [a, 0, 0, a]);
        }
        assert_eq!(
            renderer.offscreen(&missing, scale).unwrap().pixels,
            renderer.offscreen(&fallback, scale).unwrap().pixels
        );
    }
}
