//! Attach an inbox to one desktop pane. Only the desktop knows its ID.
use crate::{scene, view::View};
use lil_layout::PaneId;
use lil_macos::window::TextField;
use lil_mail::pane::Mail;
pub use lil_mail::pane::{OPERATIONS, Operation};
use lil_scene::Scene;
use std::path::Path;

#[cfg(test)]
mod timing;

pub struct MailPane {
    pub pane: PaneId,
    pub app: Mail,
}

impl MailPane {
    pub fn new(pane: PaneId, source: Option<&Path>) -> Self {
        Self {
            pane,
            app: Mail::new(source),
        }
    }

    pub fn field(&self) -> Option<TextField<'_>> {
        let mut field = self.app.field()?;
        // The desktop reserves the first field ID for the command palette.
        field.id = field.id.checked_add(1)?;
        Some(field)
    }

    pub fn draw(&mut self, view: &mut View, native: bool) -> Scene {
        let focused = view.session.selection().focused_pane == self.pane;
        let mut visible = false;
        let frame = view.draw_with(|scene, pane, opacity| {
            if pane.id == self.pane {
                visible = true;
                self.app
                    .draw(scene, pane.rect.inset(3.), opacity, focused && native);
            } else {
                scene::placeholder(scene, pane, opacity);
            }
        });
        if !visible {
            self.app.hide();
        }
        frame
    }
}
