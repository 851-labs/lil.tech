//! AppKit windows, Core Text layout and Metal rendering on macOS.
//!
//! On macOS 14 or later, use [`window`] to run a single AppKit window on the
//! main thread. Publish its accessibility elements through [`access`].
//! [`Renderer::offscreen`] draws a scene into an [`Image`] without a window.
//! Layout uses points. The rendering scale specifies pixels per point.
//!
//! Use [`truncate_line`] to fit one line or [`Paragraph`] to wrap text.
//! To highlight a word, ask for the rectangles that cover its UTF-8 byte
//! range. A word that wraps can occupy more than one rectangle.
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
pub mod appearance;
mod atlas;
pub mod controls;
mod metal;
pub mod symbols;
mod text;
pub mod window;

pub use metal::{Image, Renderer};
pub use text::paragraph::{Paragraph, ParagraphLine, PreparedParagraph};
pub use text::truncate::truncate_line;
