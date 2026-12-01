//! Draws a [`Workspace`] and feeds it key presses, clicks and time.
//!
//! The view holds no layout of its own. On every frame it advances the workspace's springs by
//! the time since the last frame, asks where everything is, and puts a `div` at each rectangle.
//! While anything is moving it asks GPUI for another frame; at rest it draws nothing.

use std::time::Instant;

use gpui::{
    Context, DispatchPhase, Div, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Rgba, Window, canvas, div, prelude::*, px, rgb,
};
use lil_layout::{Axis, DividerFrame, DividerId, PaneFrame, Rect, TabFrame, TabId, Workspace};
use lil_motion::{Spring, SpringParams};

use crate::commands::{self, Command, Held, KEY_CONTEXT};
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
/// The most time one frame may advance the motion by. After a stall, the motion picks up where
/// it was instead of skipping ahead.
const LONGEST_STEP: f32 = 0.05;
/// How far a resize key moves a divider, in points.
const RESIZE_STEP: f32 = 48.0;
/// How far the pointer has to move with a tab pressed before it drags the tab, in points.
/// Short of that, the press is a click.
const DRAG_THRESHOLD: f32 = 4.0;

/// A divider being dragged.
struct Drag {
    divider: DividerId,
    axis: Axis,
    /// From the divider's centre to where the pointer took hold of it.
    grab: f32,
}

/// A tab with the mouse button down on it.
struct TabPress {
    tab: TabId,
    /// Where the pointer was when the button went down, along the tab bar.
    x: f32,
    /// The pointer has moved far enough since for this to be a drag.
    dragging: bool,
}

/// The scripted demo, part way through.
struct Demo {
    /// The next step of the script.
    step: usize,
    /// How long until it runs, in seconds of the motion's time.
    wait: f32,
}

pub struct WorkspaceView {
    workspace: Workspace,
    focus_handle: FocusHandle,
    /// When the last frame was drawn, while anything is moving.
    last_frame: Option<Instant>,
    slow_motion: bool,
    /// 1 in slow motion. Time itself eases into it and out of it.
    slowness: Spring,
    drag: Option<Drag>,
    tab_press: Option<TabPress>,
    demo: Option<Demo>,
    /// The time every frame advances by, when it isn't the time since the last one: see
    /// `offscreen.rs`.
    fixed_step: Option<f32>,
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
            workspace: Workspace::default(),
            focus_handle,
            last_frame: None,
            slow_motion: false,
            slowness: Spring::at(0.0),
            drag: None,
            tab_press: None,
            demo: None,
            fixed_step: None,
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

    /// The key event of the binding that just matched. A press runs its command. A repeat, from
    /// a key that's held down, runs it only if the command is one that repeats, and if what it
    /// did last time has had time to show: see [`Command::held`].
    fn key_went_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(command) = self.key_command.take() else {
            return;
        };
        cx.stop_propagation();
        let runs = !event.is_held
            || match command.held() {
                Held::Once => false,
                Held::Again => true,
                Held::WhenTabsCatchUp => self.workspace.shows_active_tab(),
                Held::WhenRingCatchesUp => self.workspace.ring_is_on_focused_pane(),
            };
        if runs {
            self.run(command, cx);
        }
    }

    /// Does what a key press, a click or a script asks for.
    pub fn run(&mut self, command: Command, cx: &mut Context<Self>) {
        self.apply(command);
        cx.notify();
    }

    fn apply(&mut self, command: Command) {
        let workspace = &mut self.workspace;
        match command {
            Command::Split(direction) => {
                workspace.split(direction);
            }
            Command::ClosePane => workspace.close_pane(),
            Command::Focus(direction) => workspace.focus(direction),
            Command::FocusNext { forward } => workspace.focus_next(forward),
            Command::Resize(direction) => workspace.resize(direction, RESIZE_STEP),
            Command::Swap(direction) => workspace.swap(direction),
            Command::MoveToEdge(direction) => workspace.move_to_edge(direction),
            Command::ToggleZoom => workspace.toggle_zoom(),
            Command::NewTab => {
                workspace.new_tab();
            }
            Command::CloseTab => workspace.close_tab(),
            Command::NextTab { forward } => workspace.next_tab(forward),
            Command::GoToTab(index) => workspace.go_to_tab(index),
            Command::MoveTab { forward } => workspace.move_tab(forward),
            Command::ToggleSlowMotion => {
                self.slow_motion = !self.slow_motion;
                self.slowness
                    .set_target(if self.slow_motion { 1.0 } else { 0.0 });
            }
            Command::PlayDemo => self.play_demo(0.0),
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
            self.apply(command);
        }
        // A demo that's waiting for its next step still needs frames to count the time.
        true
    }

    // Dragging a divider

    fn grab_divider(
        &mut self,
        divider: &DividerFrame,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let (start, len) = divider.rect.span(divider.axis);
        self.workspace.grab_divider(divider.id);
        self.drag = Some(Drag {
            divider: divider.id,
            axis: divider.axis,
            grab: along(divider.axis, event.position) - (start + len / 2.0),
        });
        cx.notify();
    }

    // Dragging a tab

    /// The button went down on a tab: that selects it. If the pointer then moves far enough
    /// before the button comes up, it drags the tab along the tab bar.
    fn press_tab(&mut self, tab: TabId, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.workspace.activate_tab(tab);
        self.tab_press = Some(TabPress {
            tab,
            x: event.position.x.as_f32(),
            dragging: false,
        });
        cx.notify();
    }

    // The pointer, wherever it is

    fn pointer_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            // The button came up somewhere the window didn't hear of.
            self.pointer_released(cx);
            return;
        }
        if let Some(drag) = &self.drag {
            self.workspace
                .drag_divider(drag.divider, along(drag.axis, event.position) - drag.grab);
            cx.notify();
        }
        if let Some(press) = &mut self.tab_press {
            let x = event.position.x.as_f32();
            if !press.dragging && (x - press.x).abs() > DRAG_THRESHOLD {
                // The tab is taken hold of where the pointer is now, not where it was pressed,
                // so it doesn't jump the threshold's width to catch up.
                press.dragging = true;
                self.workspace.grab_tab(press.tab, x);
            }
            if press.dragging {
                self.workspace.drag_tab(x);
                cx.notify();
            }
        }
    }

    fn pointer_released(&mut self, cx: &mut Context<Self>) {
        let divider = self.drag.take().is_some();
        let tab = self.tab_press.take().is_some_and(|press| press.dragging);
        if tab {
            self.workspace.release_tab();
        }
        if divider || tab {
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
                        view.update(cx, |view, cx| view.pointer_released(cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    // Drawing
    // Drawing

    /// Advances everything that moves by the time since the last frame, and asks for another
    /// frame if anything is still moving.
    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        // The first frame after rest starts the clock: no time has passed for the motion yet.
        let since_last = self.last_frame.map_or(0.0, |last| {
            now.duration_since(last).as_secs_f32().min(LONGEST_STEP)
        });
        let dt = self.fixed_step.unwrap_or(since_last);
        let mut moving = self.slowness.step(dt, SpringParams::new(0.5, 0.0), 1e-3);
        let scale = 1.0 + (SLOW - 1.0) * self.slowness.value().clamp(0.0, 1.0);
        moving |= self.step_demo(dt * scale);
        // With Reduce Motion on, every spring lands at once.
        let step = if cx.reduce_motion() { 60.0 } else { dt * scale };
        moving |= self.workspace.tick(step);
        self.last_frame = moving.then_some(now);
        if moving && self.fixed_step.is_none() {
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
                cx.listener(move |view, event, _, cx| view.press_tab(id, event, cx)),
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
                    view.workspace.focus_pane(id);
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
        let dragged = self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.divider == divider.id);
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
                cx.listener(move |view, event, _, cx| view.grab_divider(&frame, event, cx)),
            )
    }
}

#[cfg(feature = "offscreen")]
impl WorkspaceView {
    /// Makes every frame advance time by `step` seconds, whatever the clock says.
    pub fn set_fixed_step(&mut self, step: f32) {
        self.fixed_step = Some(step);
    }

    /// Nothing is moving, and no demo is playing.
    pub fn is_at_rest(&self) -> bool {
        self.last_frame.is_none()
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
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
        self.workspace.set_bounds(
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
        let frame = self.workspace.frame();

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

/// A point's coordinate along an axis.
fn along(axis: Axis, point: gpui::Point<gpui::Pixels>) -> f32 {
    match axis {
        Axis::Horizontal => point.x.as_f32(),
        Axis::Vertical => point.y.as_f32(),
    }
}
