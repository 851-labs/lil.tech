use std::time::Duration;

use lil_motion::{Animations, Spring, SpringParams};

const PRECISION: f32 = 0.0001;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn animations() -> Animations<u32> {
    Animations::new(SpringParams::new(0.35, 0.0), PRECISION)
}

#[test]
fn interruption_between_frames_preserves_velocity_at_every_refresh_rate() {
    // Use a large origin so rounding a timestamp before subtraction would lose the input.
    let start = Duration::from_secs(1_000_000);
    let params = SpringParams::new(0.35, 0.15);
    let mut reference = Spring::from_to(0., 1.);
    reference.step(0.065, params, PRECISION);
    let at_release = reference.value();
    reference.set_target(0.);
    reference.step(0.035, params, PRECISION);

    for hz in [30, 60, 90, 120, 144, 240] {
        let mut motion = Animations::new(params, PRECISION);
        motion.set_target(start, 1, 1.);
        let mut frames = (1..)
            .map(|i| start + Duration::from_secs_f64(i as f64 / hz as f64))
            .peekable();
        for elapsed in [65, 66, 100] {
            let at = start + ms(elapsed);
            while frames.peek().unwrap() < &at {
                motion.advance_to(frames.next().unwrap());
            }
            if elapsed == 65 {
                motion.set_target(at, 1, 0.);
                assert!((motion.value(&1) - at_release).abs() < 0.00001, "{hz} Hz");
            } else {
                assert!(motion.advance_to(at));
                if elapsed == 66 {
                    assert!(motion.value(&1) > at_release, "{hz} Hz lost velocity");
                }
            }
        }
        assert!(
            (motion.value(&1) - reference.value()).abs() < 0.00001,
            "{hz} Hz"
        );
        assert!(!motion.advance_to(start + ms(2000)));
        assert_eq!(motion.value(&1), 0.);
        assert!(motion.is_idle());
    }
}

#[test]
fn late_input_and_tied_events_use_the_latest_sample_once() {
    let mut motion = animations();
    motion.set_target(ms(10), 1, 1.);
    motion.advance_to(ms(50));
    let mut on_time = motion.clone();
    let sample = motion.value(&1);
    assert!(motion.advance_to(ms(5)));
    motion.set_target(ms(20), 1, -1.);
    motion.set_target(ms(50), 1, 0.);
    assert_eq!(motion.value(&1), sample);
    on_time.set_target(ms(50), 1, 0.);
    for at in [50, 51, 150, 1000] {
        assert_eq!(motion.advance_to(ms(at)), on_time.advance_to(ms(at)));
        assert_eq!(motion.value(&1), on_time.value(&1));
    }
}

#[test]
fn a_jump_advances_other_keys_and_clears_only_its_own_velocity() {
    let mut motion = animations();
    assert!(motion.is_idle());
    assert_eq!(motion.value(&1), 0.);
    motion.set_target(ms(10), 1, 80.);
    motion.set_target(ms(10), 2, -80.);
    assert!(motion.advance_to(ms(10)));
    assert!(motion.advance_to(ms(40)));
    assert_eq!(motion.value(&1), -motion.value(&2));
    let before = motion.value(&2);
    motion.jump_to(ms(70), 1, 15.);
    assert!(motion.value(&2) < before);
    assert_eq!(motion.value(&1), 15.);
    assert!(motion.advance_to(ms(90)));
    assert_eq!(motion.value(&1), 15.);
    motion.remove(&2);
    motion.remove(&2);
    assert!(motion.is_idle());
    assert_eq!(motion.value(&2), 0.);
    motion.set_target(ms(100), 2, 1.);
    assert!(!motion.is_idle());
    assert!(!motion.advance_to(Duration::MAX));
    assert_eq!(motion.value(&2), 1.);
}

#[test]
fn reduced_motion_finishes_all_keys_and_does_not_replay_skipped_motion() {
    let mut motion = animations();
    motion.jump_to(ms(0), 1, 20.);
    motion.set_target(ms(0), 1, 0.);
    motion.set_target(ms(0), 2, 1.);
    assert!(motion.advance_to(ms(80)));
    motion.set_reduced_motion(true);
    assert_eq!(motion.value(&1), 0.);
    assert_eq!(motion.value(&2), 1.);
    assert!(motion.is_idle());
    motion.set_target(ms(100), 3, -10.);
    assert_eq!(motion.value(&3), -10.);
    motion.set_reduced_motion(false);
    assert!(!motion.advance_to(ms(500)));
    motion.set_target(ms(500), 3, 0.);
    assert!(motion.advance_to(ms(510)));
    assert!((-10.0..0.0).contains(&motion.value(&3)));
}

#[test]
#[should_panic]
fn zero_precision_would_keep_requesting_frames() {
    Animations::<u32>::new(SpringParams::new(0.35, 0.), 0.);
}

#[test]
#[should_panic]
fn nonfinite_targets_cannot_keep_the_clock_running() {
    animations().set_target(ms(0), 1, f32::NAN);
}
