use crate::{App, Catalog, Context, Element, Event, Input, Rect, Scene, Ui};
use lil_input::Buttons;
use lil_motion::{Animations, SpringParams};
use std::time::Duration;

/// The host can forward an unhandled event and coalesce redraw requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub handled: bool,
    pub redraw: bool,
}

/// Counts work for this session, including frames explicitly requested in tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub views: u64,
    pub frames: u64,
    pub events: u64,
}

/// A portable instance of an app. Supply monotonic timestamps from one clock.
/// Render only while [Self::needs_frame] is true or when the OS requests a frame.
/// Model changes immediately replace the hit targets, even between two draws.
pub struct Runtime<A: App> {
    model: A,
    pub(crate) ui: Ui<A::Action>,
    buttons: Buttons,
    motion: Animations<u32>,
    now: Duration,
    reduced: bool,
    moving: bool,
    dirty: bool,
    error: Option<String>,
    stats: Statistics,
}

impl<A: App> Runtime<A> {
    pub fn new(mut model: A, width: f32, height: f32) -> Self {
        let bounds = viewport(width, height);
        let cx = Context {
            at: Duration::ZERO,
            bounds,
            reduced_motion: false,
            focused: None,
        };
        model.event(
            &Event::Resize {
                width: bounds.w,
                height: bounds.h,
            },
            cx,
        );
        let mut runtime = Self {
            model,
            ui: Ui::new(bounds),
            buttons: Buttons::default(),
            motion: Animations::new(SpringParams::new(0.18, 0.), 0.001),
            now: Duration::ZERO,
            reduced: false,
            moving: false,
            dirty: true,
            error: None,
            stats: Statistics::default(),
        };
        runtime.changed(bounds);
        runtime
    }

    pub fn model(&self) -> &A {
        &self.model
    }

    pub fn statistics(&self) -> Statistics {
        self.stats
    }

    pub fn focused(&self) -> Option<u32> {
        self.buttons.focused()
    }

    /// Last externally supplied document revision for a multiline editor.
    pub fn editor_revision(&self, id: u32) -> Option<u64> {
        self.ui
            .editor_for(id)
            .filter(|e| e.multiline)
            .map(|e| e.revision)
    }

    pub fn captured(&self) -> Option<u32> {
        self.buttons.captured()
    }

    /// Elements in reading order. Text editors expose their name but not the contents.
    pub fn elements(&self) -> &[Element] {
        &self.ui.elements
    }

    pub fn bounds(&self, id: u32) -> Option<Rect> {
        self.elements()
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.bounds)
    }

    pub fn needs_frame(&self) -> bool {
        self.dirty || self.moving || !self.motion.is_idle()
    }

    pub fn is_animating(&self) -> bool {
        self.moving || !self.motion.is_idle()
    }

    /// The last error from a local control or shortcut. Script errors go to the caller.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    pub fn set_reduced_motion(&mut self, enabled: bool) {
        if self.reduced == enabled {
            return;
        }
        self.reduced = enabled;
        self.motion.set_reduced_motion(enabled);
        self.changed(self.ui.bounds());
    }

    // A change can start new motion while the app is idle. Sample it immediately,
    // before the first frame can arrive late enough for the motion to have settled.
    fn changed(&mut self, bounds: Rect) {
        self.moving = self.model.animate(self.now, self.reduced);
        self.rebuild(bounds);
    }

    fn tick(&mut self, at: Duration) {
        self.now = self.now.max(at);
        let was_moving = self.moving;
        self.moving = self.model.animate(self.now, self.reduced);
        if was_moving || self.moving {
            self.rebuild(self.ui.bounds());
        }
        self.dirty |= !self.motion.is_idle();
        self.motion.advance_to(self.now);
    }

    fn rebuild(&mut self, bounds: Rect) {
        let mut next = Ui::new(bounds);
        self.model.view(&mut next);
        self.stats.views += 1;
        self.buttons.reconcile(&next.targets, bounds);
        // An editor gets focus when a new document is mounted. Recomputing
        // this same view must not steal focus back from a toolbar button.
        if let Some(id) = self.model.take_focus() {
            self.buttons.focus(id);
        } else if self.buttons.focused().is_none()
            && let Some(editor) = next
                .editors
                .iter()
                .find(|e| e.multiline && self.ui.editor_for(e.id).is_none())
        {
            self.buttons.focus(editor.id);
        }
        for target in &self.ui.targets {
            if !next.has_id(target.id) {
                self.motion.remove(&target.id);
            }
        }
        self.ui = next;
        self.sync_styles();
        self.dirty = true;
    }

    fn sync_styles(&mut self) {
        for target in &self.ui.targets {
            let style = self.buttons.state(target.id);
            let amount = if style.pressed {
                -0.16
            } else if style.hovered {
                0.09
            } else {
                0.
            };
            if amount != 0. || self.motion.value(&target.id) != 0. {
                self.motion.set_target(self.now, target.id, amount);
            } else {
                // A press and a release can arrive at the same timestamp,
                // before the first sample has moved away from zero.
                self.motion.remove(&target.id);
            }
        }
    }

    fn control(&mut self, event: Input) -> bool {
        let reply = self.buttons.input(event);
        if reply.redraw {
            self.sync_styles();
            self.dirty = true;
        }
        if let Some(id) = reply.activated
            && let Some(&(_, action)) = self.ui.actions.iter().find(|(k, _)| *k == id)
        {
            self.apply(action);
        }
        reply.handled
    }

    fn apply(&mut self, action: A::Action) {
        match self.model.update(action) {
            Ok(()) => self.changed(self.ui.bounds()),
            Err(err) => self.error = Some(err),
        }
    }

    /// Invoke an explicitly listed action using the same model as the window.
    pub fn command(&mut self, at: Duration, name: &str) -> Result<(), String> {
        self.invoke(at, name, None).map(drop)
    }

    /// A text action requires exactly one argument, including when it's empty.
    pub fn invoke(
        &mut self,
        at: Duration,
        name: &str,
        argument: Option<&str>,
    ) -> Result<String, String> {
        let catalog = Catalog::new(A::ACTIONS).map_err(|e| e.to_string())?;
        self.tick(at);
        catalog
            .invoke_with_text(name, argument, |key, text| self.invoke_key(key, text))
            .map_err(|e| e.to_string())
    }

    pub(crate) fn invoke_key(
        &mut self,
        key: A::Action,
        argument: Option<&str>,
    ) -> Result<String, String> {
        let response = self.model.invoke(key, argument)?;
        self.changed(self.ui.bounds());
        Ok(response)
    }

    pub fn input(&mut self, at: Duration, event: Event) -> Reply {
        self.tick(at);
        self.stats.events += 1;
        let handled = self.dispatch(event);
        Reply {
            handled,
            redraw: self.needs_frame(),
        }
    }

    fn dispatch(&mut self, event: Event) -> bool {
        let resize = if let Event::Resize { width, height } = event {
            Some(viewport(width, height))
        } else {
            None
        };
        let bounds = resize.unwrap_or(self.ui.bounds());
        let cx = Context {
            at: self.now,
            bounds,
            reduced_motion: self.reduced,
            focused: self.focused(),
        };
        // Native input can race removal of an editor. Never send the text to
        // the next document occupying the same rectangle.
        if let Event::Edit { id, .. } | Event::Submit(id) = event
            && (self.ui.editor_for(id).is_none() || self.focused() != Some(id))
        {
            return false;
        }

        let custom = self.model.event(&event, cx);
        if custom || resize.is_some() {
            if matches!(
                event,
                Event::Input(
                    Input::Release { .. }
                        | Input::Cancel
                        | Input::Press { .. }
                        | Input::Move { pressed: false, .. }
                )
            ) {
                self.buttons.input(Input::Cancel);
            }
            self.changed(bounds);
            return true;
        }
        match event {
            Event::Input(event) => self.control(event),
            Event::Key(key) => {
                if let Some(action) = self.model.shortcut(key) {
                    self.control(Input::Cancel);
                    self.apply(action);
                    true
                } else {
                    key.control_event().is_some_and(|e| self.control(e))
                }
            }
            _ => false,
        }
    }

    /// A plain-text description of the window. Field values stay private.
    pub fn inspect(&self) -> String {
        use std::fmt::Write;
        let r = self.ui.bounds();
        let mut out = format!(
            "{} × {}   views={} frames={} events={} animating={} focused={:?} captured={:?}",
            r.w,
            r.h,
            self.stats.views,
            self.stats.frames,
            self.stats.events,
            self.is_animating(),
            self.focused(),
            self.captured()
        );
        for el in self.elements() {
            let r = el.bounds;
            write!(
                out,
                "\n{} {:?} {:?} x={:.1} y={:.1} w={:.1} h={:.1}{}",
                el.id,
                el.role,
                el.label,
                r.x,
                r.y,
                r.w,
                r.h,
                if el.enabled { "" } else { " disabled" }
            )
            .unwrap();
        }
        out
    }

    /// Sample an inspectable scene, including the contents of visible fields.
    pub fn draw(&mut self, at: Duration) -> Scene {
        self.frame(at, false, None)
    }

    pub(crate) fn frame(
        &mut self,
        at: Duration,
        native: bool,
        paragraph: Option<crate::ui::PaintParagraph>,
    ) -> Scene {
        self.tick(at);
        self.stats.frames += 1;
        self.dirty = false;
        self.ui
            .paint(&self.buttons, &self.motion, native, paragraph)
    }
}

fn viewport(w: f32, h: f32) -> Rect {
    let size = |n: f32| if n.is_finite() { n.max(0.) } else { 0. };
    Rect::new(0., 0., size(w), size(h))
}
