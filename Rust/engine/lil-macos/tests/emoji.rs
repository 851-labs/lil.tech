#![cfg(target_os = "macos")]

use lil_macos::{Paragraph, Renderer};
use lil_scene::{Align, Color, Rect, Scene};

#[test]
fn mixed_text_keeps_intrinsic_colors_and_fades_as_one_line() {
    let text = "旅 📷 写真 🔴 右";
    let view = Rect::new(0., 0., 240., 40.);
    let mut renderer = Renderer::new().unwrap();
    for bold in [false, true] {
        let paragraph = Paragraph::new(text, view.w, 22., bold, view.h).unwrap();
        let bounds = |glyph: &str| {
            let start = text.find(glyph).unwrap();
            paragraph.range_bounds(start..start + glyph.len())[0]
        };
        let camera = bounds("📷");
        let red = bounds("🔴");
        let cut = (camera.x + camera.w * 0.5).round();
        for scale in [1., 2.] {
            let mut draw = |tint: Color, width| {
                let mut scene = Scene::new(view);
                scene.with_clip(Rect { w: width, ..view }, |s| {
                    s.text(view, text, 22., tint, bold, Align::Left)
                });
                renderer.offscreen(&scene, scale).unwrap()
            };
            let green = Color::rgb(0x00ff00);
            let full = draw(green, view.w);
            let blue = draw(Color::rgb(0x0000ff), view.w);
            let half = draw(green.opacity(0.5), view.w);
            let clipped = draw(green, cut);
            let (mut lens, mut circle, mut left, mut right) = (0, 0, 0, 0);
            for (i, &pixel) in full.pixels.as_chunks::<4>().0.iter().enumerate() {
                let x = (i as u32 % full.width) as f32 / scale;
                let y = (i as u32 / full.width) as f32 / scale;
                let [b, g, r, a] = pixel;
                let other = blue.pixels.as_chunks::<4>().0[i];
                assert!(b <= a && g <= a && r <= a);
                assert_eq!(
                    clipped.pixels.as_chunks::<4>().0[i],
                    if x < cut { pixel } else { [0; 4] }
                );
                for (channel, faded) in pixel.into_iter().zip(half.pixels.as_chunks::<4>().0[i]) {
                    assert!(faded.abs_diff(channel / 2) <= 1);
                }
                if other != pixel {
                    assert_eq!(pixel, [0, a, 0, a]);
                    assert_eq!(other, [a, 0, 0, a]);
                    left += usize::from(x < camera.x);
                    right += usize::from(x > red.right());
                } else if a > 200 {
                    // A camera includes gray metal. The red circle also
                    // catches a red/blue channel swap in the RGBA upload.
                    lens += usize::from(camera.contains(x, y) && b > 25 && r > 25);
                    circle += usize::from(red.contains(x, y) && r > 170 && b < 80);
                }
            }
            assert!(lens > 30 && circle > 30 && left > 30 && right > 30);
        }
    }
}

#[test]
fn widening_one_or_both_atlases_keeps_the_first_label_intact() {
    let mut renderer = Renderer::new().unwrap();
    let view = Rect::new(0., 0., 160., 36.);
    let mut draw = |text: &str| {
        let mut scene = Scene::new(view);
        scene.text(view, text, 18., Color::rgb(0xffd465), false, Align::Left);
        renderer.offscreen(&scene, 2.).unwrap().pixels
    };
    let label = "A 📷 文 B";
    let first = draw(label);
    for prefix in ["", "🚀"] {
        // Text can extend beyond the clip. This label forces a new stride.
        draw(&format!("{prefix}{}", "W".repeat(60)));
        assert_eq!(first, draw(label));
    }
}
