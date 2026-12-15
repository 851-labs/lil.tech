//! Mount the example inside one pane. The window owns drawing order and focus.
use crate::{scene, view::View};
pub use lil_mail::pane::{Mail, OPERATIONS, Operation};
use lil_scene::Scene;

pub fn draw(mail: &mut Mail, view: &mut View, native: bool) -> Scene {
    let focused = view.session.selection().focused_pane == mail.pane;
    let mut visible = false;
    let frame = view.draw_with(|scene, pane, opacity| {
        if pane.id == mail.pane {
            visible = true;
            mail.draw(scene, pane.rect.inset(3.), opacity, focused && native);
        } else {
            scene::placeholder(scene, pane, opacity);
        }
    });
    if !visible {
        mail.hide();
    }
    frame
}
