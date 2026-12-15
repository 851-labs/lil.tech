//! The macOS backend. Window coordinates are points, output dimensions are pixels.

#![cfg(target_os = "macos")]

mod metal;

pub use metal::{Image, Renderer};
