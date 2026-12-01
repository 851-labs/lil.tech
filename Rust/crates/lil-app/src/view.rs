//! Draws a [`Workspace`] and feeds it key presses, clicks and time.
//!
//! The view holds no layout of its own. On every frame it advances the workspace's springs by
//! the time since the last frame, asks where everything is, and puts a `div` at each rectangle.
//! While anything is moving it asks GPUI for another frame; at rest it draws nothing.

use std::time::Instant;

use gpui::{
    Context, Div, FocusHandle, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Window,
    div, prelude::*, px, rgb,
};
use lil_layout::{Axis, DividerFrame, DividerId, PaneFrame, Rect, TabFrame, Workspace};
use lil_motion::{Spring, SpringParams};

use crate::commands::{self, Command, KEY_CONTEXT};
use crate::{demo, theme};

/// The height of the tab bar, which is also the window's title bar.
const TITLE_BAR: f32 = 44.0;
/// Where the tab bar starts: after the window's traffic lights.
const TABS_LEFT: f32 = 84.0;
/// The room kept at the tab bar's right for the slow motion badge.
const TABS_RIGHT: f32 = 150.0;
/// The height of the strip at the bottom: key hints, and the commands that just ran.
const STRIP: f32 = 44.0;
/// The room around the panes, on top of half the gap between them.
const MARGIN: f32 = 6.0;
/// How fast time runs in slow motion.
const SLOW: f32 = 0.25;
/// The most time one frame may advance the motion by. After a stall, the motion picks up where
/// it was instead of skipping ahead.
const LONGEST_STEP: f32 = 0.05;
/// How far a resize key moves a divider, in points.
const RESIZE_STEP: f32 = 48.0;

/// A divider being dragged.
struct Drag {
    divider: DividerId,
    axis: Axis,
    /// From the divider's centre to where the pointer took hold of it.
    grab: f32,
}

/// A command that just ran, shown in the bottom strip for a moment.
struct Echo {
    shortcut: Option<String>,
    label: String,
    age: f32,
    /// How many places it is from the newest: 0 for the newest itself.
    place: Spring,
    opacity: Spring,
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
    echoes: Vec<Echo>,
    demo: Option<Demo>,
    /// The time every frame advances by, when it isn't the time since the last one: see
    /// `offscreen.rs`.
    fixed_step: Option<f32>,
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
            echoes: Vec::new(),
            demo: None,
            fixed_step: None,
        };
        if let Some(lead_in) = demo_after {
            view.play_demo(lead_in);
        }
        view
    }

    /// Does what a key press or a click asks for.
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
        self.echo(command);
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

    // The commands that just ran

    /// Shows a command in the bottom strip. The ones before it move along to make room.
    fn echo(&mut self, command: Command) {
        for echo in &mut self.echoes {
            echo.place.set_target(echo.place.target() + 1.0);
        }
        self.echoes.push(Echo {
            shortcut: command.shortcut(),
            label: command.label(),
            age: 0.0,
            place: Spring::from_to(-0.7, 0.0),
            opacity: Spring::from_to(0.0, 1.0),
        });
    }

    fn step_echoes(&mut self, dt: f32) -> bool {
        const PLACES: f32 = 3.0;
        const SECONDS: f32 = 1.8;
        let params = SpringParams::new(0.3, 0.15);
        for echo in &mut self.echoes {
            echo.age += dt;
            if echo.age > SECONDS || echo.place.target() >= PLACES {
                echo.opacity.set_target(0.0);
            }
            echo.place.step(dt, params, 1e-3);
            echo.opacity.step(dt, params, 1e-3);
        }
        self.echoes
            .retain(|echo| !(echo.opacity.target() == 0.0 && echo.opacity.is_settled()));
        // An echo at rest is still waiting to fade, so frames keep coming until they're gone.
        !self.echoes.is_empty()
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

    fn pointer_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        self.workspace
            .drag_divider(drag.divider, along(drag.axis, event.position) - drag.grab);
        cx.notify();
    }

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
        moving |= self.step_echoes(dt);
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
        place(tab.pill)
            .opacity(tab.presence)
            .rounded(px(8.))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .text_size(px(13.))
            .text_color(rgb(if tab.active {
                theme::TEXT
            } else {
                theme::MUTED
            }))
            .when(!tab.active, |pill| {
                pill.hover(|style| style.bg(rgb(theme::TAB_HOVER)))
            })
            // A click on a tab isn't a click on the title bar behind it.
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    view.workspace.activate_tab(id);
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

    /// A command that just ran, in the bottom strip. The newest is right of the middle, and the
    /// ones before it are to its left, so they read in the order they ran.
    fn echo_pill(&self, echo: &Echo, width: f32, height: f32) -> Div {
        // Wide enough for the longest: "⌘⌃⇧← move to left edge".
        const PLACE: f32 = 236.0;
        div()
            .absolute()
            .left(px(width / 2.0 + PLACE * (0.5 - echo.place.value())))
            .w(px(PLACE))
            .top(px(height - STRIP))
            .h(px(STRIP - 4.0))
            .opacity(echo.opacity.value().clamp(0.0, 1.0))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .h(px(30.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(9.))
                    .bg(rgb(theme::HUD))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .whitespace_nowrap()
                    .text_size(px(14.))
                    .children(echo.shortcut.clone().map(|shortcut| {
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .child(shortcut)
                    }))
                    .child(div().text_color(rgb(theme::TEXT)).child(echo.label.clone())),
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
                (height - TITLE_BAR - STRIP).max(0.0),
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
        let pills: Vec<Div> = frame
            .tabs
            .iter()
            .filter(|tab| tab.pill.w >= 1.0)
            .map(|tab| self.tab_pill(tab, cx))
            .collect();
        let slow_motion = div()
            .absolute()
            .top(px(13.))
            .right(px(14.))
            .opacity(self.slowness.value().clamp(0.0, 1.0))
            .text_size(px(12.))
            .text_color(rgb(theme::ACCENT))
            .child("slow motion ¼×");

        // Tabs' panes, then what belongs on top of them. While tabs slide past each other, the
        // active one is on top, and one that's fading out is underneath.
        let mut back_to_front: Vec<&TabFrame> = frame.tabs.iter().collect();
        back_to_front.sort_by(|a, b| {
            a.active
                .cmp(&b.active)
                .then(a.presence.total_cmp(&b.presence))
        });
        let mut panes = Vec::new();
        let mut rings = Vec::new();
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
                rings.push(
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

        let hints = [
            Command::Split(lil_layout::Direction::Right),
            Command::Split(lil_layout::Direction::Down),
            Command::ClosePane,
            Command::NewTab,
            Command::NextTab { forward: true },
            Command::ToggleSlowMotion,
            Command::PlayDemo,
        ]
        .map(|command| {
            format!(
                "{} {}",
                command.shortcut().unwrap_or_default(),
                command.label()
            )
        })
        .join("   ·   ");
        let hints = div()
            .absolute()
            .bottom(px(2.))
            .left_0()
            .w_full()
            .h(px(STRIP))
            // The hints give way to the commands that just ran.
            .opacity(
                1.0 - self
                    .echoes
                    .iter()
                    .map(|echo| echo.opacity.value().clamp(0.0, 1.0))
                    .fold(0.0, f32::max),
            )
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(11.))
            .text_color(rgb(theme::MUTED))
            .child(hints);
        let echoes: Vec<Div> = self
            .echoes
            .iter()
            .map(|echo| self.echo_pill(echo, width, height))
            .collect();

        let root = div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::WINDOW))
            .text_color(rgb(theme::TEXT))
            .on_mouse_move(cx.listener(|view, event, _, cx| view.pointer_moved(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    if view.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            );
        commands::on_actions(root, cx)
            .child(title_bar)
            .child(indicator)
            .children(pills)
            .child(slow_motion)
            .children(panes)
            .children(rings)
            .children(dividers)
            .child(hints)
            .children(echoes)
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
