//! One spring per WebAssembly instance. Times are in seconds.

use lil_motion::{Spring, SpringParams};
use std::cell::Cell;

thread_local! {
    static SPRING: Cell<Spring> = const { Cell::new(Spring::at(0.0)) };
}

fn update<T>(change: impl FnOnce(&mut Spring) -> T) -> T {
    let mut spring = SPRING.get();
    let result = change(&mut spring);
    SPRING.set(spring);
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn jump(value: f32) {
    update(|spring| spring.jump(value));
}

#[unsafe(no_mangle)]
pub extern "C" fn set_target(target: f32) {
    update(|spring| spring.set_target(target));
}

#[unsafe(no_mangle)]
pub extern "C" fn set_velocity(velocity: f32) {
    update(|spring| spring.set_velocity(velocity));
}

#[unsafe(no_mangle)]
pub extern "C" fn step(elapsed: f32, period: f32, bounce: f32, precision: f32) -> i32 {
    let params = SpringParams::new(period, bounce);
    i32::from(update(|spring| spring.step(elapsed, params, precision)))
}

#[unsafe(no_mangle)]
pub extern "C" fn value() -> f32 {
    SPRING.get().value()
}

#[unsafe(no_mangle)]
pub extern "C" fn velocity() -> f32 {
    SPRING.get().velocity()
}
