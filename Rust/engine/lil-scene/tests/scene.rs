use lil_scene::{Align, Color, Command, Rect, Scene};

const WINDOW: Rect = Rect::new(0.0, 0.0, 120.0, 80.0);
const INK: Color = Color::rgb(0x3366ff);

#[test]
fn nested_clips_preserve_alignment_and_restore_each_parent() {
    let mut scene = Scene::new(WINDOW);
    let pane = Rect::new(-20.0, 10.0, 100.0, 80.0);
    scene.with_clip(pane, |scene| {
        scene.with_clip(Rect::new(10.0, 0.0, 110.0, 50.0), |scene| {
            scene.text(pane, "pane 2", 12.0, INK, true, Align::Center);
        });
        scene.rect(WINDOW, INK);
    });
    scene.rect(WINDOW, INK);

    let [
        Command::Text(label),
        Command::Quad(inside),
        Command::Quad(outside),
    ] = scene.commands()
    else {
        panic!("expected the label followed by two rectangles");
    };
    assert_eq!(label.bounds, pane);
    assert_eq!(label.clip, Rect::new(10.0, 10.0, 70.0, 40.0));
    assert_eq!(label.align, Align::Center);
    assert_eq!(label.text, "pane 2");
    assert!(label.bold && !label.monospace);
    assert_eq!(inside.clip, Rect::new(0.0, 10.0, 80.0, 70.0));
    assert_eq!(outside.clip, WINDOW);
}

#[test]
fn a_focus_ring_fits_the_pane_even_when_only_a_sliver_is_visible() {
    let mut scene = Scene::new(WINDOW);
    let pane = Rect::new(119.0, 20.0, 30.0, 6.0);
    scene.quad(pane, Color::TRANSPARENT, 10.0, 4.0, INK);
    let [Command::Quad(ring)] = scene.commands() else {
        panic!("expected the border even with a transparent fill");
    };
    assert_eq!(ring.bounds, pane);
    assert_eq!(ring.clip, Rect::new(119.0, 20.0, 1.0, 6.0));
    assert_eq!(ring.radius, 3.0);
    assert_eq!(ring.border, 3.0);
    assert_eq!(ring.stroke, INK);
}

#[test]
fn invisible_drawing_leaves_no_commands() {
    let mut scene = Scene::new(WINDOW);
    let outside = Rect::new(120.0, 0.0, 40.0, 12.0);
    scene.with_clip(outside, |_| panic!("empty clip"));
    scene.rect(outside, INK);
    scene.rect(Rect::default(), INK);
    scene.rect(WINDOW, Color::TRANSPARENT);
    scene.quad(WINDOW, Color::TRANSPARENT, 1.0, 0.0, INK);
    scene.text(outside, "offscreen", 12.0, INK, false, Align::Left);
    scene.text(WINDOW, "", 12.0, INK, false, Align::Right);
    scene.text(WINDOW, "zero", 0.0, INK, false, Align::Left);
    scene.monospace(outside, "offscreen", 12., INK, Align::Left);
    scene.monospace(WINDOW, "invalid", f32::NAN, INK, Align::Left);
    scene.monospace(WINDOW, "hidden", 12., Color::TRANSPARENT, Align::Left);
    assert!(scene.commands().is_empty());
}

#[test]
fn opacity_multiplies_alpha_and_mixing_uses_straight_channels() {
    let faded = INK.opacity(0.5).opacity(0.5);
    assert_eq!([faded.r, faded.g, faded.b, faded.a], [0.2, 0.4, 1.0, 0.25]);
    let middle = faded.mix(Color::TRANSPARENT, 0.5);
    assert_eq!(
        [middle.r, middle.g, middle.b, middle.a],
        [0.1, 0.2, 0.5, 0.125]
    );
    assert_eq!(faded.mix(INK, 1.2), INK);
    assert_eq!(faded.mix(INK, -0.2), faded);
}
