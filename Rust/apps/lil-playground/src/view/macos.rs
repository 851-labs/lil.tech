//! The hosted layout shares the canvas hit regions and typed actions with the portable layout.
use super::*;
use lil_ui::{Decoration, SystemStyle};

pub(super) fn stage(
    app: &Playground,
    layout: Layout,
    ui: &mut Ui<Command>,
    s: SystemStyle,
) -> Canvas {
    let strong = s.increase_contrast;
    // Keep the warm puck distinct from the blue destination, including when
    // the user's accent is graphite. Darken the ink over light backgrounds.
    let ink = |color: Color, amount| color.mix(s.text, if strong { 0.42 } else { amount });
    let position = if s.dark {
        ink(s.orange, 0.16)
    } else {
        ink(s.orange.mix(s.red, 0.36), 0.24)
    };
    let style = Canvas {
        panel: if s.dark {
            s.control.mix(s.text, 0.05)
        } else {
            s.control
        },
        edge: if strong { s.secondary } else { s.separator },
        text: s.text,
        muted: if strong {
            s.text
        } else {
            s.secondary.mix(s.text, 0.22)
        },
        position,
        target: ink(s.blue, 0.16),
        track: s.text.opacity(if strong { 0.85 } else { 0.36 }),
        tick: s.text.opacity(if strong { 0.8 } else { 0.44 }),
        puck: s.orange,
        rim: ink(s.orange, 0.14),
        body: s.body,
        caption: s.caption.max(11.),
    };
    let background = if s.dark {
        s.window
    } else {
        s.window.mix(s.text, 0.035)
    };
    ui.fill(ui.bounds(), background, 0.);
    // The title bar is outside the canvas. Use its former inset for live readouts.
    let top = ui.bounds().y + 18.;
    let stage = Rect::new(
        layout.stage.x,
        top,
        layout.stage.w,
        layout.stage.bottom() - top,
    );
    for panel in [stage, layout.chart, layout.controls] {
        ui.quad(panel, style.panel, 16., 1., style.edge);
    }
    let [readings, _, bar] = column(stage.inset(18.), 0., [Fixed(56.), Weight(1.), Fixed(32.)]);
    meters(&app.motion, readings, ui, style, 26.);
    track(app, layout, ui, style);
    let [status, hint, trailing] = row(bar, 8., [Fixed(127.), Weight(1.), Fixed(127.)]);
    let [_, reset] = row(trailing, 0., [Weight(1.), Fixed(80.)]);
    let [icon, state] = row(status, 6., [Fixed(17.), Weight(1.)]);
    let motion = &app.motion;
    let symbol = if motion.paused {
        "pause.circle"
    } else {
        "waveform.path"
    };
    ui.symbol(
        Symbol::new(symbol),
        icon,
        if motion.running() {
            style.position
        } else {
            style.muted
        },
    );
    ui.label(2, state, app.state(), s.body, s.text, true, Align::Left);
    ui.label(
        4,
        hint,
        if motion.reduced() {
            "Drag the puck or click to set a target."
        } else {
            "Flick the puck, click a target or scrub the graph."
        },
        s.body,
        style.muted,
        false,
        Align::Center,
    );
    ui.system_button(
        3,
        reset,
        Control::button("Reset", Command::Reset),
        ButtonFace::Push,
    );

    style
}

pub(super) fn toolbar(
    motion: &Motion,
    layout: Layout,
    ui: &mut Ui<Command>,
    style: Canvas,
) -> [Rect; 4] {
    for region in [layout.lane, layout.plot] {
        ui.context_item(region, 40, Some("arrow.left.arrow.right"));
        ui.context_item(region, 41, Some("arrow.counterclockwise"));
        ui.context_item(
            region,
            42,
            Some(if motion.paused { "play" } else { "pause" }),
        );
    }
    let [group, _, reduce] = row(
        layout.toolbar,
        8.,
        [
            Fixed(346.),
            Weight(1.),
            Fixed(if motion.system_reduce { 208. } else { 164. }),
        ],
    );
    // Only AppKit controls belong over glass. The switch label is part of
    // the Metal scene and stays beside the group.
    let glass = Rect::new(group.x, group.y - 4., group.w, group.h + 8.);
    if !ui.decorate(45, glass, Decoration::Glass) {
        ui.quad(
            glass,
            Color {
                a: 1.,
                ..style.panel
            },
            22.,
            1.,
            style.edge,
        );
    }
    let [reverse, replay, pause] = row(glass.inset(8.), 6., [Fixed(100.), Weight(1.), Fixed(90.)]);
    [reverse, replay, pause, reduce]
}
