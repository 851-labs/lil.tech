//! Draw the session and translate GPUI input into workspace actions.
//! The session owns the layout, motion and any tab or divider being dragged.

use std::time::{Duration, Instant};

use gpui::{
    Context, DispatchPhase, Div, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Rgba, Window, canvas, div, prelude::*, px, rgb,
};
use lil_layout::{Axis, DividerFrame, PaneFrame, Rect, TabFrame};
use lil_motion::{Spring, SpringParams};
use lil_session::Session;

use crate::clock::Clock;
use crate::commands::{self, Command, KEY_CONTEXT};
use crate::{demo, theme};

/// The height of the tab bar, which is also the window's title bar.
const TITLE_BAR: f32 = 44.0;
/// Where the tab bar starts: after the window's traffic lights.
const TABS_LEFT: f32 = 84.0;
/// The room kept at the tab bar's right for the slow motion badge.
const TABS_RIGHT: f32 = 150.0;
/// The room around the panes, on top of half the gap between them.
const MARGIN: f32 = 6.0;
/// How fast time runs in slow motion.
const SLOW: f32 = 0.25;

/// The scripted demo, part way through.
struct Demo {
    /// The next step of the script.
    step: usize,
    /// How long until it runs, in seconds of the motion's time.
    wait: f32,
}

pub struct WorkspaceView {
    session: Session,
    focus_handle: FocusHandle,
    clock: Clock,
    slow_motion: bool,
    /// 1 in slow motion. Time itself eases into it and out of it.
    slowness: Spring,
    demo: Option<Demo>,
    /// A pointer to draw: where it is, and whether its button is down. A frame rendered
    /// offscreen has no cursor in it, so `offscreen.rs` has its pointer drawn.
    drawn_pointer: Option<(f32, f32, bool)>,
    /// What a frame rendered offscreen says is going on, such as which key is held.
    drawn_caption: Option<String>,
    /// The command of the key binding that just matched, until its key event comes by.
    key_command: Option<Command>,
}

impl WorkspaceView {
    /// `demo_after` plays the demo once that many seconds have passed.
    pub fn new(demo_after: Option<f32>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut view = Self {
            session: Session::default(),
            focus_handle,
            clock: Clock::default(),
            slow_motion: false,
            slowness: Spring::at(0.0),
            demo: None,
            drawn_pointer: None,
            drawn_caption: None,
            key_command: None,
        };
        if let Some(lead_in) = demo_after {
            view.play_demo(lead_in);
        }
        view
    }

    /// A key binding matched, and this is its command. Whether the key was pressed just now or
    /// is being held down decides what happens, and that isn't known yet: GPUI runs a binding's
    /// action before it shows anyone the key event. So the command waits here, and the event is
    /// let through to [`Self::key_went_down`], which is next.
    pub fn key_asked_for(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.key_command = Some(command);
        cx.propagate();
        // An action that didn't come from a key has no key event behind it.
        cx.defer_in(window, |view, _, cx| {
            if let Some(command) = view.key_command.take() {
                view.run(command, cx);
            }
        });
    }

    /// GPUI tells us here whether this was a repeat. Only workspace actions repeat.
    fn key_went_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(command) = self.key_command.take() else {
            return;
        };
        cx.stop_propagation();
        if !event.is_held {
            self.run(command, cx);
        } else if let Command::Workspace(action) = command {
            let at = self.input_time(cx);
            if self.session.repeat(at, action) {
                cx.notify();
            }
        }
    }

    pub fn run(&mut self, command: Command, cx: &mut Context<Self>) {
        let at = self.input_time(cx);
        self.apply(at, command);
        cx.notify();
    }

    /// GPUI's key and mouse events have no timestamps. Sample the clock in the callback.
    fn input_time(&mut self, cx: &Context<Self>) -> Duration {
        let dt = self.clock.input(
            Instant::now(),
            self.session.workspace().held_tab().is_some(),
        );
        let reduce_motion = cx.reduce_motion();
        let at = if dt == 0. {
            self.session.time()
        } else {
            self.motion_time(dt, reduce_motion).0
        };
        // A repeat can arrive before the previous action has had a chance to draw.
        if reduce_motion {
            self.session.finish_animations();
        }
        at
    }

    fn apply(&mut self, at: Duration, command: Command) {
        match command {
            Command::Workspace(action) => self.session.dispatch(at, action),
            Command::ToggleSlowMotion => {
                self.session.advance_to(at);
                self.slow_motion = !self.slow_motion;
                self.slowness
                    .set_target(if self.slow_motion { 1.0 } else { 0.0 });
            }
            Command::PlayDemo => {
                self.session.advance_to(at);
                self.play_demo(0.0);
            }
        }
    }

    // The scripted demo

    /// Starts the demo, `lead_in` seconds from now, or stops it if it's playing.
    fn play_demo(&mut self, lead_in: f32) {
        self.demo = match self.demo {
            Some(_) => None,
            None => Some(Demo {
                step: 0,
                wait: lead_in + demo::SCRIPT[0].0 as f32 / 1000.0,
            }),
        };
    }

    /// Runs the demo's steps that are due after `dt` more seconds of the motion's time. The
    /// script is stepped with the frames, like the springs, so it's the same on every run.
    fn step_demo(&mut self, dt: f32) -> bool {
        let Some(demo) = &mut self.demo else {
            return false;
        };
        demo.wait -= dt;
        while let Some(demo) = &mut self.demo {
            if demo.wait > 0.0 {
                break;
            }
            let (_, command) = demo::SCRIPT[demo.step];
            demo.step += 1;
            match demo::SCRIPT.get(demo.step) {
                Some(&(wait, _)) => demo.wait += wait as f32 / 1000.0,
                None => self.demo = None,
            }
            self.apply(self.session.time(), command);
        }
        // A demo that's waiting for its next step still needs frames to count the time.
        true
    }

    fn pointer_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.session.has_pointer_capture() {
            return;
        }
        let at = self.input_time(cx);
        let changed = if event.pressed_button == Some(MouseButton::Left) {
            self.session
                .move_pointer(at, event.position.x.as_f32(), event.position.y.as_f32())
        } else {
            // The button came up somewhere the window didn't hear of. This is a hover.
            self.session.cancel_pointer(at)
        };
        if changed {
            cx.notify();
        }
    }

    fn pointer_released(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if !self.session.has_pointer_capture() {
            return;
        }
        let at = self.input_time(cx);
        if self
            .session
            .release_pointer(at, event.position.x.as_f32(), event.position.y.as_f32())
        {
            cx.notify();
        }
    }

    /// Hears of the pointer moving and its button coming up wherever that happens, even outside
    /// the window, which is where a drag often ends up. Elements only hear of the pointer while
    /// it's over them.
    fn pointer_listeners(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let moved = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        moved
                            .update(cx, |view, cx| view.pointer_moved(event, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        view.update(cx, |view, cx| view.pointer_released(event, cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    // Drawing

    /// Return the next session timestamp and whether the window's own effects need a frame.
    fn motion_time(&mut self, dt: f32, reduce_motion: bool) -> (Duration, bool) {
        let mut moving = if reduce_motion {
            self.slowness.finish();
            false
        } else {
            self.slowness.step(dt, SpringParams::new(0.5, 0.0), 1e-3)
        };
        let scale = 1.0 + (SLOW - 1.0) * self.slowness.value().clamp(0.0, 1.0);
        let step = dt * scale;
        moving |= self.step_demo(step);
        (self.session.time() + Duration::from_secs_f32(step), moving)
    }

    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dragging = self.session.workspace().held_tab().is_some();
        let dt = self.clock.frame(Instant::now(), dragging);
        let reduce_motion = cx.reduce_motion();
        let (at, effects_moving) = self.motion_time(dt, reduce_motion);
        let mut moving = self.session.advance_to(at);
        if reduce_motion {
            // The demo can change both the layout and slow motion on this frame.
            self.session.finish_animations();
            self.slowness.finish();
            moving = false;
        }
        if !moving && !effects_moving {
            // Keep the clock running for a stationary hold, even without redraws.
            if !dragging {
                self.clock.pause();
            }
        } else if self.clock.is_live() {
            window.request_animation_frame();
        }
    }

    fn tab_pill(&self, tab: &TabFrame, cx: &Context<Self>) -> Div {
        let id = tab.id;
        // A tab that's dragged is lifted over the others: it gets a plate of its own to cover
        // them, in the highlight's colour if it's the active tab.
        let plate = Rgba {
            a: tab.lift,
            ..theme::mix(theme::TAB_HOVER, theme::TAB_ACTIVE, tab.selected)
        };
        place(tab.pill)
            .opacity(tab.presence)
            .rounded(px(8.))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .text_size(px(13.))
            .text_color(theme::mix(theme::MUTED, theme::TEXT, tab.selected))
            .bg(plate)
            .border_1()
            .border_color(Rgba {
                a: tab.lift,
                ..rgb(theme::BORDER)
            })
            .when(!tab.active && tab.lift == 0.0, |pill| {
                pill.hover(|style| style.bg(rgb(theme::TAB_HOVER)))
            })
            // A press on a tab isn't a press on the title bar behind it.
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    let at = view.input_time(cx);
                    view.session.press_tab(at, id, event.position.x.as_f32());
                    cx.notify();
                }),
            )
            .child(format!("tab {}", id.0))
    }

    fn pane(&self, pane: &PaneFrame, opacity: f32, cx: &Context<Self>) -> Div {
        let id = pane.id;
        let color = theme::pane_color(id.0);
        let radius = 10f32.min(pane.rect.w / 2.0).min(pane.rect.h / 2.0);
        // The numeral fits the pane. Whole sizes only: each size is a glyph to rasterize.
        let numeral = (pane.rect.w.min(pane.rect.h) * 0.4)
            .clamp(18.0, 84.0)
            .round();
        // Stand-in content: a title, a few lines, and a numeral to follow the pane by. It all
        // keeps its size and its place in the pane, so a pane that opens uncovers it.
        let lines = (0..3).map(|line| {
            let width = 44.0 + ((id.0 * 37 + line * 53) % 70) as f32;
            div()
                .w(px(width))
                .h(px(6.))
                .rounded(px(3.))
                .bg(rgb(theme::BORDER))
        });
        place(pane.rect)
            .opacity(opacity)
            .rounded(px(radius))
            .overflow_hidden()
            .bg(theme::mix(theme::PANE, theme::PANE_FOCUSED, pane.focus))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    let at = view.input_time(cx);
                    view.session.press_pane(at, id);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(14.))
                    .top(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .mb(px(4.))
                            .whitespace_nowrap()
                            .text_size(px(12.))
                            .text_color(theme::mix(theme::MUTED, theme::TEXT, pane.focus))
                            .child(div().size(px(8.)).rounded_full().bg(color))
                            .child(format!("pane {}", id.0)),
                    )
                    .children(lines),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .whitespace_nowrap()
                    .text_size(px(numeral))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color.opacity(0.22 + 0.4 * pane.focus))
                    .child(id.0.to_string()),
            )
    }

    fn divider(&self, divider: &DividerFrame, cx: &Context<Self>) -> Div {
        let frame = *divider;
        let dragged = self.session.dragged_divider() == Some(divider.id);
        let highlight = rgb(theme::ACCENT).opacity(0.45);
        place(divider.rect)
            .rounded(px(4.))
            .map(|handle| match divider.axis {
                Axis::Horizontal => handle.cursor_col_resize(),
                Axis::Vertical => handle.cursor_row_resize(),
            })
            .hover(|style| style.bg(highlight))
            .when(dragged, |handle| handle.bg(highlight))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    let at = view.input_time(cx);
                    view.session.press_divider(
                        at,
                        frame,
                        event.position.x.as_f32(),
                        event.position.y.as_f32(),
                    );
                    cx.notify();
                }),
            )
    }
}

#[cfg(feature = "offscreen")]
impl WorkspaceView {
    /// Startup draws can arrive at any time. Only the captured frames should
    /// count toward the demo's lead-in.
    pub fn start_replay(&mut self, step: f32, demo: bool) {
        self.clock = Clock::replay(step);
        if demo {
            self.play_demo(0.5);
        }
    }

    /// Nothing is moving, and no demo is playing.
    pub fn is_at_rest(&self) -> bool {
        self.clock.is_at_rest()
    }

    pub fn workspace(&self) -> &lil_layout::Workspace {
        self.session.workspace()
    }

    /// Draws a line of text at the bottom of the window, or takes it away.
    pub fn draw_caption(&mut self, caption: Option<String>) {
        self.drawn_caption = caption;
    }

    /// Draws a pointer at a point of the window, as one with its button down or up.
    pub fn draw_pointer(&mut self, x: f32, y: f32, pressed: bool) {
        self.drawn_pointer = Some((x, y, pressed));
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (width, height) = (viewport.width.as_f32(), viewport.height.as_f32());
        self.session.set_bounds(
            Rect::new(
                TABS_LEFT,
                8.0,
                (width - TABS_LEFT - TABS_RIGHT).max(0.0),
                TITLE_BAR - 16.0,
            ),
            Rect::new(
                MARGIN,
                TITLE_BAR - 2.0,
                (width - 2.0 * MARGIN).max(0.0),
                (height - (TITLE_BAR - 2.0) - MARGIN).max(0.0),
            ),
        );
        self.advance(window, cx);
        let frame = self.session.workspace().frame();

        let title_bar = div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(TITLE_BAR))
            .on_mouse_down(MouseButton::Left, |event, window, _| {
                match event.click_count {
                    2 => window.titlebar_double_click(),
                    _ => window.start_window_move(),
                }
            });
        let indicator = place(frame.indicator)
            .rounded(px(8.))
            .bg(rgb(theme::TAB_ACTIVE));
        // A tab with more lift is over one with less.
        let mut tabs: Vec<&TabFrame> = frame.tabs.iter().filter(|tab| tab.pill.w >= 1.0).collect();
        tabs.sort_by(|a, b| a.lift.total_cmp(&b.lift));
        let pills: Vec<Div> = tabs.into_iter().map(|tab| self.tab_pill(tab, cx)).collect();
        let slow_motion = div()
            .absolute()
            .top(px(13.))
            .right(px(14.))
            .opacity(self.slowness.value().clamp(0.0, 1.0))
            .text_size(px(12.))
            .text_color(rgb(theme::ACCENT))
            .child("slow motion ¼×");

        // Tabs' panes, each tab's with its focus ring over them, then the dividers over
        // everything. While tabs slide past each other, the active one is on top, and one that's
        // fading out is underneath: its ring is under whatever its panes are under.
        let mut back_to_front: Vec<&TabFrame> = frame.tabs.iter().collect();
        back_to_front.sort_by(|a, b| {
            a.active
                .cmp(&b.active)
                .then(a.presence.total_cmp(&b.presence))
        });
        let mut panes = Vec::new();
        let mut dividers = Vec::new();
        for tab in back_to_front {
            let Some(content) = &tab.content else {
                continue;
            };
            for pane in &content.panes {
                let opacity = pane.opacity * tab.presence;
                if opacity > 0.0 && pane.rect.w >= 1.0 && pane.rect.h >= 1.0 {
                    panes.push(self.pane(pane, opacity, cx));
                }
            }
            if content.ring.w >= 1.0 && content.ring.h >= 1.0 {
                let radius = 10f32.min(content.ring.w / 2.0).min(content.ring.h / 2.0);
                panes.push(
                    place(content.ring)
                        .opacity(tab.presence)
                        .rounded(px(radius))
                        .border_2()
                        .border_color(rgb(theme::ACCENT)),
                );
            }
            dividers.extend(
                content
                    .dividers
                    .iter()
                    .map(|divider| self.divider(divider, cx)),
            );
        }

        let root = div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::WINDOW))
            .text_color(rgb(theme::TEXT))
            .on_key_down(cx.listener(|view, event, _, cx| view.key_went_down(event, cx)))
            .child(self.pointer_listeners(cx));
        let caption = self.drawn_caption.clone().map(|caption| {
            div()
                .absolute()
                .bottom(px(16.))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(12.))
                        .py(px(5.))
                        .rounded(px(9.))
                        .bg(rgb(theme::TAB_ACTIVE))
                        .border_1()
                        .border_color(rgb(theme::BORDER))
                        .text_size(px(14.))
                        .child(caption),
                )
        });
        let pointer = self.drawn_pointer.map(|(x, y, pressed)| {
            let size = if pressed { 12.0 } else { 15.0 };
            div()
                .absolute()
                .left(px(x - size / 2.0))
                .top(px(y - size / 2.0))
                .size(px(size))
                .rounded_full()
                .border_2()
                .border_color(rgb(theme::TEXT))
                .bg(Rgba {
                    a: if pressed { 0.9 } else { 0.25 },
                    ..rgb(theme::TEXT)
                })
        });
        commands::on_actions(root, cx)
            .child(title_bar)
            .child(indicator)
            .children(pills)
            .child(slow_motion)
            .children(panes)
            .children(dividers)
            .children(pointer)
            .children(caption)
    }
}

/// An element at a rectangle of the window.
fn place(rect: Rect) -> Div {
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.w))
        .h(px(rect.h))
}
