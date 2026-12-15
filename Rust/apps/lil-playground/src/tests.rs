use super::*;
use lil_ui::{Catalog, Rect};

const WINDOW: Rect = Rect::new(0., 0., 880., 620.);
const RATES: [u32; 6] = [30, 60, 90, 120, 144, 240];

fn ms(t: u64) -> Duration {
    Duration::from_millis(t)
}

fn input(app: &mut Playground, at: Duration, event: Input) {
    app.animate(at, false);
    assert!(app.event(
        &Event::Input(event),
        Context {
            bounds: WINDOW,
            at,
            focused: None,
            reduced_motion: false,
        }
    ));
}

#[test]
fn grabbing_a_moving_puck_preserves_the_offset_and_flick_across_frame_rates() {
    let layout = Layout::new(WINDOW);
    let samples = RATES.map(|hz| {
        let mut app = Playground::default();
        app.update(Command::Left).unwrap();
        app.animate(ms(75), false);
        let value = app.motion.pose.spring.value();
        let [center, y] = layout.puck(value);
        let x = center + 11.;
        input(&mut app, ms(75), Input::Press { x, y });
        assert_eq!(app.motion.pose.spring.value(), value);
        let mut frame = 1;
        let frame_time = |i| ms(75) + Duration::from_secs_f64(i as f64 / hz as f64);
        for (t, offset) in [(101, -31.), (130, -97.), (175, -140.)] {
            while frame_time(frame) < ms(t) {
                assert!(!app.animate(frame_time(frame), false));
                frame += 1;
            }
            input(
                &mut app,
                ms(t),
                Input::Move {
                    x: x + offset,
                    y,
                    pressed: true,
                },
            );
            let [moved, _] = layout.puck(app.motion.pose.spring.value());
            assert!((moved - center - offset).abs() < 0.001);
        }
        input(&mut app, ms(182), Input::Release { x: x - 150., y });
        let launch = app.motion.pose.spring;
        assert!(launch.velocity() < 0.);
        assert_eq!(launch.target(), 0.);
        assert!(app.animate(ms(201), false));
        let later = app.motion.pose.spring;
        assert!(later.value() < launch.value());
        assert!(!app.animate(ms(5000), false));
        assert_eq!(app.motion.pose.spring.value(), 0.);
        (launch, later)
    });
    assert!(samples.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn replay_keeps_every_input_interval_and_preserves_the_interrupted_velocity() {
    let mut motion = Motion::default();
    motion.reverse();
    motion.advance(ms(67), false);
    let before = motion.pose.spring;
    motion.reverse();
    let redirected = motion.pose.spring;
    assert_eq!(redirected.value(), before.value());
    assert_eq!(redirected.velocity(), before.velocity());
    motion.advance(ms(107), false);
    motion.tune(Tuning::SMOOTH);
    let adjusted = motion.pose.spring;
    motion.advance(ms(154), false);
    motion.drag(36., 0., true);
    motion.advance(ms(207), false);
    motion.drag(40., 120., false);
    let launch = motion.pose.spring;
    assert_eq!(launch.target(), 100.);
    motion.advance(ms(302), false);
    let moving = motion.pose.spring;
    assert!(!motion.advance(ms(3500), false));

    let mut now = ms(3500);
    for rate in RATES {
        motion.replay();
        let mut frame = 1;
        for (time, expected) in [
            (67, redirected),
            (107, adjusted),
            (207, launch),
            (302, moving),
        ] {
            let step = ms(4 * time);
            let at = |n| Duration::from_secs_f64(n as f64 / rate as f64);
            while at(frame) < step {
                motion.advance(now + at(frame), false);
                frame += 1;
            }
            motion.advance(now + step, false);
            assert_eq!(motion.pose.spring, expected, "{rate} Hz at {time} ms");
        }
        now += ms(10000);
        assert!(!motion.advance(now, false));
    }
}

#[test]
fn scrubbing_uses_plot_time_and_pausing_does_not_accumulate_elapsed_time() {
    let mut app = Playground::default();
    let plot = Layout::new(WINDOW).plot;
    let x = plot.x + plot.w * 0.25;
    let y = plot.y + 16.;
    input(&mut app, ms(0), Input::Press { x, y });
    input(&mut app, ms(20), Input::Release { x, y });
    let at = app.motion.cursor;
    assert!(at.abs_diff(app.motion.duration() / 4) < Duration::from_micros(1));
    let paused = app.motion.pose.spring;
    assert_eq!(paused, app.motion.sample(at).spring);
    assert!(!app.animate(ms(1800), false));
    assert_eq!(app.motion.pose.spring, paused);
    app.update(Command::Pause).unwrap();
    assert!(app.animate(ms(1880), false));
    assert_eq!(app.motion.cursor, at + ms(20));
    assert_eq!(
        app.motion.pose.spring,
        app.motion.sample(at + ms(20)).spring
    );
}

#[test]
fn lost_capture_drops_the_throw_and_reduced_motion_finishes_without_restarting() {
    let mut app = Playground::default();
    let [x, y] = Layout::new(WINDOW).puck(100.);
    input(&mut app, ms(20), Input::Press { x, y });
    input(
        &mut app,
        ms(40),
        Input::Move {
            x: x - 140.,
            y,
            pressed: true,
        },
    );
    input(&mut app, ms(42), Input::Cancel);
    assert!(!app.drag.captured());
    assert_eq!(app.motion.pose.spring.velocity(), 0.);
    assert!(app.animate(ms(80), false));
    assert!(!app.animate(ms(100), true));
    assert_eq!(app.motion.pose.spring.value(), 100.);
    app.update(Command::Left).unwrap();
    assert_eq!(app.motion.pose.spring.value(), 0.);
    assert!(!app.animate(ms(200), false));
    app.update(Command::Right).unwrap();
    app.update(Command::ReduceMotion).unwrap();
    assert_eq!(app.motion.pose.spring.value(), 100.);
    app.update(Command::Replay).unwrap();
    assert!(!app.motion.running());
}

#[test]
fn commands_change_the_same_tuning_as_the_controls() {
    let catalog = Catalog::new(Playground::ACTIONS).unwrap();
    let mut app = Playground::default();
    for name in ["smooth", "longer", "less-damping"] {
        catalog.invoke(name, |key| app.update(key)).unwrap();
    }
    assert_eq!(
        app.motion.pose.tuning,
        Tuning {
            ms: 550,
            damping: 65
        }
    );
    assert!(app.status().contains("duration=550ms"));
    assert!(app.status().contains("damping=0.65"));
    app.animate(ms(10_000), false);
    app.update(Command::Reset).unwrap();
    assert_eq!(app.motion.pose.tuning, Tuning::BOUNCY);
    assert!(!app.motion.running());
    app.update(Command::Reverse).unwrap();
    assert!(app.animate(ms(10_010), false));
}

#[test]
fn both_window_sizes_keep_the_puck_and_plot_separate() {
    for bounds in [WINDOW, Rect::new(0., 0., 650., 560.)] {
        let layout = Layout::new(bounds);
        assert!(layout.lane.intersection(layout.plot).is_none());
        assert!(layout.plot.w > 220. && layout.plot.h > 95.);
        for value in [-40., 0., 45., 100., 140.] {
            let [x, y] = layout.puck(value);
            assert!(layout.lane.inset(20.).contains(x, y));
            assert!((layout.position(x) - value).abs() < 0.001);
        }
    }
}

#[test]
fn runtime_seeks_exactly_and_can_branch_from_a_moving_frame() {
    use lil_ui::Runtime;

    let mut runtime = Runtime::new(Playground::default(), WINDOW.w, WINDOW.h);
    runtime.draw(ms(0));
    assert!(!runtime.needs_frame());
    let status = runtime.invoke(ms(0), "seek", Some("65")).unwrap();
    assert!(status.contains("Paused") && status.contains("time=65ms"));
    let at = runtime.model().motion.pose.spring;
    assert!(at.velocity() > 0.);
    assert_eq!(runtime.model().motion.cursor, ms(65));
    for invalid in ["", "infinity", "-1", "999999"] {
        assert!(runtime.invoke(ms(0), "seek", Some(invalid)).is_err());
        assert_eq!(runtime.model().status(), status);
    }
    runtime.command(ms(1), "reverse").unwrap();
    assert_eq!(runtime.model().motion.pose.spring.velocity(), at.velocity());
    runtime.draw(ms(10));
    assert!(runtime.needs_frame());
    runtime.draw(ms(5000));
    assert!(!runtime.needs_frame());
    runtime.command(ms(5000), "replay").unwrap();
    runtime.draw(ms(5260));
    assert_eq!(runtime.model().motion.pose.spring.velocity(), at.velocity());
    assert_eq!(runtime.model().motion.pose.spring.target(), 0.);
}

#[test]
fn runtime_controls_fit_and_follow_the_same_commands() {
    use lil_ui::Runtime;

    for (width, height) in [(650., 560.), (880., 620.), (1300., 730.)] {
        let mut runtime = Runtime::new(Playground::default(), width, height);
        for (i, element) in runtime.elements().iter().enumerate() {
            let r = element.bounds;
            assert!(r.y >= 32. && r.right() <= width && r.bottom() <= height);
            for other in &runtime.elements()[..i] {
                assert!(
                    r.intersection(other.bounds).is_none(),
                    "{element:?} overlaps {other:?}"
                );
            }
        }
        let button = runtime.bounds(40).unwrap();
        let x = button.x + 5.;
        let y = button.y + 8.;
        runtime.input(ms(10), Event::Input(Input::Press { x, y }));
        runtime.input(ms(20), Event::Input(Input::Release { x, y }));
        assert_eq!(runtime.model().motion.pose.spring.target(), 0.);
        runtime.input(ms(65), Event::Key(KeyPress::new(Key::Right)));
        assert_eq!(runtime.model().motion.pose.spring.target(), 100.);
        runtime.input(ms(75), Event::Input(Input::Activate(43)));
        assert!(runtime.model().motion.reduced());
        assert!(runtime.model().motion.pose.spring.is_settled());
    }
}

#[test]
fn system_motion_changes_refresh_an_idle_view_and_cancel_replay() {
    let mut runtime = lil_ui::Runtime::new(Playground::default(), WINDOW.w, WINDOW.h);
    runtime.draw(ms(0));
    runtime.set_reduced_motion(true);
    runtime.draw(ms(1));
    assert!(!runtime.needs_frame());
    assert_eq!(runtime.model().state(), "Reduced motion");
    assert!(runtime.bounds(44).is_some());
    assert!(runtime.bounds(43).is_none());
    assert!(
        !runtime
            .elements()
            .iter()
            .find(|e| e.id == 41)
            .unwrap()
            .enabled
    );
    assert!(runtime.invoke(ms(1), "seek", Some("65")).is_err());
    runtime.set_reduced_motion(false);
    assert!(runtime.bounds(43).is_some());
    runtime.command(ms(2), "replay").unwrap();
    runtime.draw(ms(322));
    assert!(runtime.needs_frame());
    runtime.set_reduced_motion(true);
    runtime.draw(ms(330));
    assert!(!runtime.needs_frame());
    assert_eq!(runtime.model().motion.pose.spring.value(), 100.);
    runtime.set_reduced_motion(false);
    runtime.draw(ms(350));
    assert!(!runtime.needs_frame());
}

#[test]
fn inspecting_a_tiny_graph_then_resizing_recovers_the_chart() {
    let mut runtime = lil_ui::Runtime::new(Playground::default(), 1., 1.);
    runtime.draw(ms(0));
    runtime.input(
        ms(10),
        Event::Resize {
            width: WINDOW.w,
            height: WINDOW.h,
        },
    );
    runtime.draw(ms(10));
    assert!(runtime.bounds(13).unwrap().w > 40.);
}

#[test]
fn native_presets_follow_custom_tuning_and_scripts_without_moving_focus() {
    use lil_ui::{Role, Runtime, SystemStyle, Widget};
    let mut rt = Runtime::new(Playground::default(), WINDOW.w, WINDOW.h);
    rt.set_system_style(Some(SystemStyle::default()));
    let check = |rt: &Runtime<Playground>, selected| {
        for id in 15..=17 {
            let element = rt.elements().iter().find(|el| el.id == id).unwrap();
            assert_eq!(rt.system_controls().widget(id), Some(Widget::Segment(15)));
            assert_eq!(
                element.role,
                Role::Choice {
                    selected: selected == Some(id)
                }
            );
        }
    };
    check(&rt, Some(17));
    assert!(rt.input(ms(0), Event::Input(Input::Activate(16))).handled);
    assert_eq!(rt.model().motion.pose.tuning, Tuning::SMOOTH);
    check(&rt, Some(16));
    assert!(rt.input(ms(1), Event::Input(Input::Activate(23))).handled);
    assert_eq!(rt.model().motion.pose.tuning.ms, 550);
    check(&rt, None);
    rt.command(ms(2), "quick").unwrap();
    check(&rt, Some(15));
    assert_eq!(rt.focused(), Some(23));
    rt.command(ms(3), "shorter").unwrap();
    rt.command(ms(4), "shorter").unwrap();
    assert_eq!(rt.model().motion.pose.tuning.ms, 150);
    assert!(!rt.input(ms(4), Event::Input(Input::Activate(21))).handled);
}

#[test]
fn only_native_playback_buttons_sit_on_glass_and_the_fallback_is_opaque() {
    use lil_ui::{Color, Decoration, DrawOptions, Runtime, SystemStyle, scene};
    let mut rt = Runtime::new(Playground::default(), WINDOW.w, WINDOW.h);
    let style = SystemStyle {
        body: 13.,
        caption: 11.,
        control: Color::rgb(0xffffff).opacity(0.25),
        ..Default::default()
    };
    rt.set_system_style(Some(style));
    for (width, height) in [(650., 560.), (880., 620.), (1300., 730.)] {
        rt.input(ms(0), Event::Resize { width, height });
        let layout = Layout::new(rt.viewport());
        let [(45, group, Decoration::Glass)] = *rt.system_controls().decorations() else {
            panic!("missing playback group")
        };
        for (i, el) in rt.elements().iter().enumerate() {
            let r = el.bounds;
            assert!(
                rt.elements()[..i]
                    .iter()
                    .all(|other| r.intersection(other.bounds).is_none()),
                "{el:?}"
            );
            if el.role != lil_ui::Role::Label {
                assert!(rt.system_controls().widget(el.id).is_some());
                assert!(r.intersection(layout.lane).is_none());
                assert!(r.intersection(layout.plot).is_none());
            }
            assert_eq!(group.intersection(r).is_some(), (40..=42).contains(&el.id));
        }
    }
    let group = rt.system_controls().decorations()[0].1;
    rt.set_system_style(Some(SystemStyle {
        reduce_transparency: true,
        ..style
    }));
    assert!(rt.system_controls().decorations().is_empty());
    let scene = rt.draw_hosted(ms(1000), DrawOptions::default());
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, scene::Command::Quad(q) if q.bounds == group && q.fill == Color::rgb(0xffffff))
    }));
    assert!(!rt.needs_frame());
}

#[test]
fn native_playback_preserves_canvas_gestures_and_sleeps_at_rest() {
    use lil_ui::{Runtime, SystemStyle, Widget};
    let mut rt = Runtime::new(Playground::default(), 650., 560.);
    rt.set_system_style(Some(SystemStyle::default()));
    let layout = Layout::new(rt.viewport());
    let [x, y] = layout.puck(100.);
    assert!(rt.input(ms(1), Event::Input(Input::Press { x, y })).handled);
    assert!(rt.model().drag.captured());
    rt.input(ms(2), Event::Input(Input::Cancel));
    rt.command(ms(2), "reset").unwrap();
    let x = layout.plot.x + layout.plot.w / 2.;
    let y = layout.plot.y + 10.;
    for input in [Input::Press { x, y }, Input::Release { x, y }] {
        assert!(rt.input(ms(3), Event::Input(input)).handled);
    }
    assert!(rt.model().motion.paused);
    assert_eq!(rt.model().motion.cursor, rt.model().motion.duration() / 2);
    assert!(rt.input(ms(4), Event::Input(Input::Activate(42))).handled);
    assert!(rt.model().motion.running());
    assert_eq!(rt.system_controls().widget(43), Some(Widget::Switch));
    assert!(rt.input(ms(5), Event::Input(Input::Activate(43))).handled);
    assert!(rt.model().motion.reduced());
    assert!(!rt.input(ms(6), Event::Input(Input::Activate(41))).handled);
    rt.set_reduced_motion(true);
    assert!(rt.system_controls().widget(43).is_none());
    assert!(rt.bounds(44).is_some());
    rt.draw(ms(1000));
    assert!(!rt.needs_frame());
}
