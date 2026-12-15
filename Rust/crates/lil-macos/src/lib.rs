//! The macOS backend. Window coordinates are points, output dimensions are pixels.

#![cfg(target_os = "macos")]

pub mod access;
mod atlas;
mod metal;
mod text;
pub mod window;

pub use metal::{Image, Renderer};
pub use text::paragraph::{Paragraph, ParagraphLine};
