use lil_input::{Drag, DragSample};
use std::time::Duration;

fn ms(t: u64) -> Duration {
    Duration::from_millis(t)
}

#[test]
fn a_click_stays_at_the_origin_and_dragging_starts_past_the_threshold() {
    let mut drag = Drag::default();
    let origin = [40., 70.];
    let click = DragSample {
        position: origin,
        ..DragSample::default()
    };
    drag.press(ms(0), [60., 75.], origin);
    assert!(drag.captured() && !drag.dragging());
    assert_eq!(drag.update(ms(10), [64., 75.]), Some(click));
    assert_eq!(drag.release(ms(20), [61., 77.]), Some(click));
    assert_eq!(drag.sample(), None);

    drag.press(ms(30), [60., 75.], origin);
    assert!(drag.update(ms(40), [63., 78.]).unwrap().dragging);
    assert!(drag.dragging());
    let back = drag.release(ms(50), [60., 75.]).unwrap();
    assert_eq!(back.position, origin);
    assert!(back.dragging);
}

#[test]
fn final_sample_keeps_the_grab_offset_and_can_cross_the_threshold_itself() {
    let mut drag = Drag::new(2.);
    drag.press(ms(100), [33., 25.], [30., 10.]);
    let end = drag.release(ms(140), [30., -5.]).unwrap();
    assert_eq!(end.position, [27., -20.]);
    assert!(end.dragging && end.velocity[0] < 0. && end.velocity[1] < 0.);
    assert!(!drag.captured() && !drag.dragging());
    assert_eq!(drag.release(ms(160), [33., 25.]), None);
}

#[test]
fn cancel_and_replacement_drop_all_history() {
    let mut drag = Drag::new(0.);
    drag.press(ms(0), [0.; 2], [0.; 2]);
    assert!(drag.update(ms(10), [1.; 2]).unwrap().dragging);
    assert!(drag.cancel());
    assert!(!drag.cancel());
    assert_eq!(drag.update(ms(20), [10.; 2]), None);
    assert_eq!(drag.release(ms(30), [10.; 2]), None);
    drag.press(ms(40), [1.; 2], [0.; 2]);
    drag.update(ms(50), [100.; 2]);
    drag.press(ms(60), [3.; 2], [2.; 2]);
    assert!(!drag.dragging());
    assert_eq!(drag.sample().unwrap().velocity, [0.; 2]);
    assert_eq!(drag.sample().unwrap().position, [2.; 2]);
}

#[test]
fn tied_and_late_events_change_position_without_rewinding_the_clock() {
    let mut drag = Drag::default();
    drag.press(ms(0), [0.; 2], [0.; 2]);
    let velocity = drag.update(ms(20), [10., 0.]).unwrap().velocity;
    for (time, x) in [(20, 12.), (15, 20.), (5, 30.)] {
        let sample = drag.update(ms(time), [x, 0.]).unwrap();
        assert_eq!(sample.position, [x, 0.]);
        assert_eq!(sample.velocity, velocity);
    }
    let end = drag.release(ms(30), [30., 0.]).unwrap();
    let expected = velocity[0] * (-10_f32 / 60.).exp();
    assert!((end.velocity[0] - expected).abs() < 0.001);
}

#[test]
fn sudden_jumps_are_limited_and_holding_still_dissipates_velocity() {
    let mut drag = Drag::default();
    drag.press(ms(0), [0.; 2], [0.; 2]);
    let jump = drag.update(ms(50), [1e6, -1e6]).unwrap();
    assert!(jump.velocity[0] > 0. && jump.velocity[1] < 0.);
    assert!(jump.velocity.iter().all(|v| v.abs() <= 4000.));
    let end = drag.release(ms(1050), [1e6, -1e6]).unwrap();
    assert!(end.velocity.iter().all(|v| v.abs() < 0.001));
}

#[test]
fn identical_motion_is_independent_of_redraws_and_pointer_sampling_rate() {
    fn replay(hz: u32, redraws: usize) -> DragSample {
        let mut drag = Drag::default();
        drag.press(ms(0), [0.; 2], [0.; 2]);
        for step in 1..hz {
            let t = f64::from(step) / f64::from(hz);
            let p = [256. * t as f32, -128. * t as f32];
            let sample = drag.update(Duration::from_secs_f64(t), p);
            for _ in 0..redraws {
                assert_eq!(drag.sample(), sample);
            }
        }
        drag.release(ms(1000), [256., -128.]).unwrap()
    }
    assert_eq!(replay(60, 0), replay(60, 8));
    for hz in [24, 60, 120, 240] {
        let sample = replay(hz, 2);
        assert_eq!(sample.position, [256., -128.]);
        assert!((sample.velocity[0] - 256.).abs() < 0.01);
        assert!((sample.velocity[1] + 128.).abs() < 0.01);
    }
}

#[test]
fn invalid_coordinates_end_capture_without_poisoning_the_next_drag() {
    let mut drag = Drag::default();
    assert!(!drag.press(ms(0), [f32::NAN, 0.], [0.; 2]));
    drag.press(ms(10), [5.; 2], [0.; 2]);
    assert_eq!(drag.update(ms(20), [f32::INFINITY, 0.]), None);
    assert!(!drag.captured());
    drag.press(ms(30), [0.; 2], [f32::MAX; 2]);
    assert_eq!(drag.release(ms(40), [f32::MAX; 2]), None);
    assert!(drag.press(ms(50), [0.; 2], [0.; 2]));
    assert_eq!(drag.sample(), Some(DragSample::default()));
}
