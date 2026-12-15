//! AppKit windows, Core Text layout and Metal rendering on macOS.
//!
//! Use [`window`] to handle events or [`Renderer`] to draw a scene offscreen.
//! Layout uses points. The output image uses pixels.
//!
//! [`Paragraph`] can measure text without opening a window. To highlight a word,
//! ask for the rectangles that cover its UTF-8 byte range. A word that wraps
//! can occupy more than one rectangle.
//!
//! ```
//! use lil_macos::Paragraph;
//!
//! let text = "Please review it.";
//! let paragraph = Paragraph::new(text, 240.0, 16.0, false, 22.0).unwrap();
//! let start = text.find("review").unwrap();
//! let boxes = paragraph.range_bounds(start..start + "review".len());
//! assert_eq!(boxes.len(), 1);
//! assert!(boxes[0].w > 0.0);
//! ```

#![cfg(target_os = "macos")]

pub mod access;
mod atlas;
mod metal;
mod text;
pub mod window;

pub use metal::{Image, Renderer};
pub use text::paragraph::{Paragraph, ParagraphLine, PreparedParagraph};
pub use text::truncate::truncate_line;
