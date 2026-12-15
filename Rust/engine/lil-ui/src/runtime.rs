use crate::{
    App, Catalog, Context, DrawOptions, Element, Event, Input, Key, NativeEditors, Rect, Scene, Ui,
    Widget,
};
use lil_input::Buttons;
use lil_motion::{Animations, SpringParams};
use std::time::Duration;

/// The host can forward an unhandled event and coalesce redraw requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// The app or a built-in control consumed this event.
    pub handled: bool,
    /// The host should schedule a frame, even if the event went unhandled.
    pub redraw: bool,
}

/// Counts work for this session, including frames explicitly requested in tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// Calls to [App::view], including the initial layout.
    pub views: u64,
    /// Scenes drawn, including explicit draws while idle.
    pub frames: u64,
    /// Calls to [Runtime::input] and [Runtime::activate_menu], including unhandled events.
    pub events: u64,
}

/// A portable instance of an app. Supply elapsed time from one clock, starting
/// at zero. Earlier timestamps reuse the most recent time.
/// Render only while [Self::needs_frame] is true or when the OS requests a frame.
/// Model changes immediately replace the hit targets, even between two draws.
pub struct Runtime<A: App> {
    model: A,
    ui: Ui<A::Action>,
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
    /// Send an initial resize in window points and build the first view at
    /// time zero. Negative or nonfinite dimensions become zero.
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

    /// Borrow the app with all changes from the last input or command applied.
    pub fn model(&self) -> &A {
        &self.model
    }

    /// Content bounds after the latest resize, in window points.
    pub fn viewport(&self) -> Rect {
        self.ui.bounds()
    }

    /// Which editors to mount when the host uses [DrawOptions::native_editors].
    /// Check after input and commands, even if no frame is due yet. A second
    /// keystroke can arrive before the next draw. Give keyboard focus to
    /// the editor whose ID matches [Self::focused].
    pub fn native_editors(&self) -> NativeEditors<'_> {
        self.ui.native_editors(self.focused())
    }

    /// The model's single-line field value for a native host. This can be
    /// private data. It is excluded from inspection and accessible labels.
    pub fn field_value(&self, id: u32) -> Option<&str> {
        self.ui
            .editor_for(id)
            .filter(|e| !e.multiline)
            .map(|e| e.text.as_str())
    }

    /// Requests for the host, including menu entries and decorative surfaces.
    pub fn system_controls(&self) -> &crate::SystemControls {
        &self.ui.controls
    }

    /// Native controls in declaration order, with each element, widget and
    /// full layout frame. Apply [SystemControls::clip](crate::SystemControls::clip)
    /// to the frame. Fully hidden segments in a visible group keep their
    /// indices but have empty bounds and cannot be activated.
    pub fn system_widgets(&self) -> impl Iterator<Item = (&Element, Widget, Rect)> {
        self.ui.controls.widgets(self.elements())
    }

    /// Snapshot the cumulative counters without resetting them.
    pub fn statistics(&self) -> Statistics {
        self.stats
    }

    /// ID of the control with keyboard focus, if any.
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

    /// ID holding a pointer press, even while the pointer is outside it.
    /// Removing or disabling the control releases capture.
    pub fn captured(&self) -> Option<u32> {
        self.buttons.captured()
    }

    /// Visible elements in declaration order. Editors expose their accessible name.
    pub fn elements(&self) -> &[Element] {
        &self.ui.elements
    }

    /// Visible bounds in window points, or `None` for a missing or fully clipped element.
    pub fn bounds(&self, id: u32) -> Option<Rect> {
        self.elements()
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.bounds)
    }

    /// True while a change awaits drawing or an animation needs another sample.
    pub fn needs_frame(&self) -> bool {
        self.dirty || self.moving || !self.motion.is_idle()
    }

    /// True while the app or a built-in control is animating. Use
    /// [Self::needs_frame] to include one-time redraws.
    pub fn is_animating(&self) -> bool {
        self.moving || !self.motion.is_idle()
    }

    /// Take and clear the latest error from a local control or shortcut.
    /// Script errors go directly to the caller.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    /// Take the app's pending copy request without accessing the clipboard.
    /// A host can call this after input or commands. The text may be private
    /// and is excluded from [Self::inspect].
    pub fn take_clipboard_text(&mut self) -> Option<String> {
        self.model.take_clipboard_text()
    }

    /// Install the host appearance or return to the portable layout with
    /// `None`. A changed appearance rebuilds the UI and wakes an idle frame.
    pub fn set_system_style(&mut self, style: Option<crate::SystemStyle>) {
        if self.ui.system != style {
            self.ui.system = style;
            self.rebuild(self.ui.bounds());
        }
    }

    /// Pass a changed preference to [App::animate] and rebuild the view.
    /// Enabling reduced motion immediately finishes built-in control animations.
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
        next.system = self.ui.system;
        self.model.view(&mut next);
        self.stats.views += 1;
        let group = self.focused_group();
        self.buttons.reconcile(&next.targets, bounds);
        // Disabling one member needn't take focus away from the whole group.
        if self.buttons.focused().is_none()
            && let Some(id) = group.and_then(|group| next.segment_focus(group))
        {
            self.buttons.focus(id);
        }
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
            if !next.has_target(target.id) {
                self.motion.remove(&target.id);
            }
        }
        self.ui = next;
        self.sync_control_state();
    }

    fn focused_group(&self) -> Option<u32> {
        match self.ui.controls.widget(self.focused()?) {
            Some(Widget::Segment(first)) => Some(first),
            _ => None,
        }
    }

    // A hosted group has one focus ring. Space and Return should target its
    // current selection, even after a script changes it between keystrokes.
    fn sync_segment_focus(&mut self) {
        if let Some(group) = self.focused_group()
            && self.captured().is_none()
            && let Some(id) = self.ui.segment_focus(group)
            && self.focused() != Some(id)
        {
            self.buttons.focus(id);
        }
    }

    fn sync_control_state(&mut self) {
        self.dirty = true;
        self.sync_segment_focus();
        for target in &self.ui.targets {
            // The host draws hover and press feedback. Retire any existing
            // canvas animation when the control mounts.
            if self.ui.controls.widget(target.id).is_some() {
                self.motion.remove(&target.id);
                continue;
            }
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
        // A context command supersedes a pending click but leaves the view's
        // keyboard focus alone. It never participates in pointer hit testing.
        if let Input::Activate(id) = event
            && let Some((_, &action)) = self.ui.menu_action(id)
        {
            self.control(Input::Cancel);
            self.apply(action);
            return true;
        }
        // Start traversal at the edge of the current group so the normal
        // Tab order skips its other members and still wraps at either end.
        if let Input::Tab { reverse } = event
            && let Some(group) = self.focused_group()
        {
            let mut members = self.ui.enabled_segments(group);
            let edge = if reverse {
                members.next()
            } else {
                members.next_back()
            };
            if let Some(el) = edge {
                self.buttons.focus(el.id);
            }
        }
        let reply = self.buttons.input(event);
        if let Some(id) = reply.activated
            && let Some(&action) = self.ui.action_for(id)
            && self.apply(action)
        {
            // A successful action already rebuilt the controls and their styles.
            return reply.handled;
        }
        if reply.redraw {
            self.sync_control_state();
        }
        reply.handled
    }

    fn apply(&mut self, action: A::Action) -> bool {
        if let Err(err) = self.model.update(action) {
            self.error = Some(err);
            return false;
        }
        self.changed(self.ui.bounds());
        true
    }

    /// Invoke an action from [App::ACTIONS] that takes no argument.
    /// Discard the response text and return any error to the caller.
    pub fn command(&mut self, at: Duration, name: &str) -> Result<(), String> {
        self.invoke(at, name, None).map(drop)
    }

    /// Invoke an action by its public ID and return the app's response.
    /// Pass `Some("")` for empty text and `None` for an action without an
    /// argument. Unknown IDs and argument mismatches fail before [App::invoke].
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

    /// Advance animations to `at` and offer the event to [App::event] before
    /// shortcuts and built-in controls. Edits and submissions for an unfocused
    /// or missing editor are ignored. A resize always rebuilds the view.
    pub fn input(&mut self, at: Duration, event: Event) -> Reply {
        let owner = match event {
            Event::Input(Input::Activate(id)) => self.ui.menu_action(id).map(|(row, _)| row.owner),
            _ => None,
        };
        self.receive(at, event, owner)
    }

    /// Send [Input::Activate] for a command from [Ui::context_menu]. Supply
    /// the owner and ID captured when the menu opened. The runtime ignores
    /// a disabled or missing command and one that now belongs to another owner.
    pub fn activate_menu(&mut self, at: Duration, owner: u32, id: u32) -> Reply {
        self.receive(at, Event::Input(Input::Activate(id)), Some(owner))
    }

    fn receive(&mut self, at: Duration, event: Event, owner: Option<u32>) -> Reply {
        self.tick(at);
        self.stats.events += 1;
        // Animation can rebuild the view during tick, even for a synchronous
        // activation. Validate against the layout that will receive the event.
        let valid = match event {
            Event::Input(Input::Activate(id)) => match self.ui.menu_action(id) {
                Some((row, _)) => row.enabled && owner == Some(row.owner),
                None => owner.is_none(),
            },
            _ => true,
        };
        let handled = valid && self.dispatch(event);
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
        // The app may dismiss a popover without removing the pressed control.
        // A later mouse-up must not click through that dismissal.
        let cancel_press =
            self.captured().is_some() && matches!(&event, Event::Key(k) if k.key == Key::Escape);
        if cancel_press {
            self.control(Input::Cancel);
        }
        if custom || resize.is_some() {
            match event {
                // A drag can start on a control before the app takes over.
                // Track exits and reentries without delivering a click.
                Event::Input(drag @ Input::Move { pressed: true, .. })
                    if self.captured().is_some() =>
                {
                    self.buttons.input(drag);
                }
                Event::Input(
                    Input::Release { .. }
                    | Input::Cancel
                    | Input::Press { .. }
                    | Input::Move { pressed: false, .. },
                ) => {
                    self.buttons.input(Input::Cancel);
                }
                _ => {}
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
                    cancel_press || key.control_event().is_some_and(|e| self.control(e))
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

    /// Draw a scene at `at`, including the contents of visible fields.
    /// Check [Self::needs_frame] afterward to decide whether to draw again.
    pub fn draw(&mut self, at: Duration) -> Scene {
        self.draw_with(at, DrawOptions::default())
    }

    /// Draw at the supplied time with native editors or custom text layout.
    /// Read [Self::elements] and [Self::native_editors] after drawing so their
    /// positions match this frame, including any movement since the last input.
    pub fn draw_with(&mut self, at: Duration, options: DrawOptions<'_>) -> Scene {
        self.draw_frame(at, options, false)
    }

    /// Leave mounted system widgets to the host. After drawing, read the
    /// full layout frames from [Self::system_widgets] and the enclosing
    /// clips from [Self::system_controls]. Use [Self::elements] for the
    /// visible hit targets. Present the views and scene together.
    pub fn draw_hosted(&mut self, at: Duration, options: DrawOptions<'_>) -> Scene {
        self.draw_frame(at, options, true)
    }

    fn draw_frame(&mut self, at: Duration, options: DrawOptions<'_>, hosted: bool) -> Scene {
        self.tick(at);
        self.stats.frames += 1;
        self.dirty = false;
        self.ui.paint(&self.buttons, &self.motion, hosted, options)
    }
}

fn viewport(w: f32, h: f32) -> Rect {
    let size = |n: f32| if n.is_finite() { n.max(0.) } else { 0. };
    Rect::new(0., 0., size(w), size(h))
}
