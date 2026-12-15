#![cfg(target_os = "macos")]

use lil_macos::Renderer;
use lil_scene::{Color, Icon, Rect, Scene};

const ICONS: [Icon; 6] = [
    Icon::File,
    Icon::Folder,
    Icon::Star,
    Icon::Search,
    Icon::ChevronRight,
    Icon::ChevronLeft,
];

fn strip(size: f32, clipped: bool) -> Scene {
    let mut scene = Scene::new(Rect::new(10., 20., ICONS.len() as f32 * size, size));
    let ink = Color::rgb(0xff0000).opacity(0.5);
    for (i, icon) in ICONS.iter().enumerate() {
        let bounds = Rect::new(10. + size * i as f32, 20., size, size);
        let clip = Rect {
            w: if clipped { size / 2. } else { size },
            ..bounds
        };
        scene.with_clip(clip, |s| s.icon(*icon, bounds, ink));
    }
    scene
}

#[test]
fn icons_mirror_and_clip_without_darkening_translucent_joins() {
    let mut renderer = Renderer::new().unwrap();
    for size in [14., 16., 20., 24.] {
        for scale in [1., 2.] {
            let full = renderer.offscreen(&strip(size, false), scale).unwrap();
            let half = renderer.offscreen(&strip(size, true), scale).unwrap();
            let n = (size * scale) as usize;
            let a = full.pixels.as_chunks::<4>().0;
            let b = half.pixels.as_chunks::<4>().0;
            let mut ink = [0usize; ICONS.len()];
            let mut edges = [0usize; ICONS.len()];
            for (i, &pixel) in a.iter().enumerate() {
                let x = i % n;
                let icon = i / n % ICONS.len();
                let alpha = pixel[3];
                assert_eq!(pixel, [0, 0, alpha, alpha]);
                assert!(alpha <= 128);
                assert_eq!(b[i], if x < n / 2 { pixel } else { [0; 4] });
                ink[icon] += usize::from(alpha >= 100);
                edges[icon] += usize::from((1..100).contains(&alpha));
                if ICONS[icon] == Icon::ChevronRight {
                    let mirror = i + 2 * n - 1 - 2 * x;
                    assert!(alpha.abs_diff(a[mirror][3]) <= 1);
                }
            }
            for (i, icon) in ICONS.iter().enumerate() {
                assert!(
                    ink[i] >= n / 2 && edges[i] > 0,
                    "{icon:?}, {size} pt at {scale}x"
                );
            }
        }
    }
}
