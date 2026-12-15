//! Write an app once, then drive the same model in a window or from a test.
//!
//! ```
//! use lil_ui::{Action, App, ButtonStyle, Event, Input, Runtime, Ui};
//! use std::time::Duration;
//!
//! struct Counter(u32);
//! impl App for Counter {
//!     type Action = ();
//!     const ACTIONS: &'static [Action<()>] = &[Action::new("add", "Add one", ())];
//!
//!     fn update(&mut self, _: ()) -> Result<(), String> {
//!         self.0 += 1;
//!         Ok(())
//!     }
//!
//!     fn view(&self, ui: &mut Ui<()>) {
//!         let label = format!("Add one ({})", self.0);
//!         ui.button(1, ui.bounds().inset(12.), label, (), ButtonStyle::default());
//!     }
//! }
//!
//! let mut rt = Runtime::new(Counter(0), 200., 100.);
//! rt.input(Duration::ZERO, Event::Input(Input::Activate(1)));
//! rt.command(Duration::ZERO, "add").unwrap();
//! assert_eq!(rt.model().0, 2);
//! ```
//!
//! [Window::run] adds command-line and native entry points. Disable the
//! `native` feature to build the portable application without linking a window system.

#![forbid(unsafe_code)]

mod app;
mod control;
mod menu;
mod runtime;
mod system;
mod ui;
mod window;

pub use app::{App, Context, Event, Key, KeyPress};
pub use control::{Control, ControlState};
pub use lil_actions::{self as actions, Action, Catalog};
pub use lil_arrange as layout;
pub use lil_input::{self as input, Event as Input};
pub use lil_motion as motion;
pub use lil_scene::{self as scene, Align, Color, Icon, Rect, Scene, Symbol, SymbolWeight};
pub use menu::{MenuEntry, MenuItem, MenuRole};
pub use runtime::{Reply, Runtime, Statistics};
pub use system::{ButtonFace, ContextItem, Decoration, SystemControls, SystemStyle, Tint, Widget};
pub use ui::{ButtonStyle, DrawOptions, Editor, Element, NativeEditors, PaintParagraph, Role, Ui};
pub use window::Window;
