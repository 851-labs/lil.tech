mod macos;

use std::time::Duration;

use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{Align, ButtonFace, ButtonStyle, Color, Control, Rect, Symbol, Ui};

use crate::motion::{Motion, Tuning};
use crate::{Command, Playground};

const BG: Color = Color::rgb(0x13161c);
const PANEL: Color = Color::rgb(0x1c2029);
const EDGE: Color = Color::rgb(0x303641);
const TEXT: Color = Color::rgb(0xf2f4fb);
const MUTED: Color = Color::rgb(0xa2acbe);
const INK: Color = Color::rgb(0x321d0f);
const ORANGE: Color = Color::rgb(0xffb06b);
const MINT: Color = Color::rgb(0x77dace);

// The graph and puck share a scale, a palette and a time source on both hosts.
#[derive(Clone, Copy)]
struct Canvas {
    panel: Color,
    edge: Color,
    text: Color,
    muted: Color,
    position: Color,
    target: Color,
    track: Color,
    tick: Color,
    puck: Color,
    rim: Color,
    body: f32,
    caption: f32,
}

const PORTABLE: Canvas = Canvas {
    panel: PANEL,
    edge: EDGE,
    text: TEXT,
    muted: MUTED,
    position: ORANGE,
    target: MINT,
    track: Color::rgb(0x495466),
    tick: Color::rgb(0x525c6c),
    puck: ORANGE,
    rim: Color::rgb(0xffd4ac),
    body: 13.,
    caption: 11.,
};

// Leave room for the full overshoot of a 0–100 step at minimum damping.
const MIN: f32 = -40.;
const MAX: f32 = 140.;

#[derive(Clone, Copy)]
pub struct Layout {
    header: Rect,
    stage: Rect,
    hint: Rect,
    pub lane: Rect,
    meters: Rect,
    chart: Rect,
    pub plot: Rect,
    controls: Rect,
    toolbar: Rect,
}

impl Layout {
    pub fn new(bounds: Rect) -> Self {
        let pad = if bounds.w < 740. { 18. } else { 24. };
        let body = Rect::new(
            bounds.x + pad,
            bounds.y + 34.,
            bounds.w - 2. * pad,
            bounds.h - pad - 34.,
        );
        let [header, stage, lower, toolbar] = column(
            body,
            14.,
            [Fixed(36.), Weight(0.95), Weight(1.05), Fixed(38.)],
        );
        let [hint, lane, meters] =
            column(stage.inset(16.), 5., [Fixed(20.), Weight(1.), Fixed(44.)]);
        let [chart, controls] = row(
            lower,
            14.,
            [Weight(1.), Fixed((body.w * 0.38).clamp(274., 360.))],
        );
        let plot = Rect::new(chart.x + 48., chart.y + 48., chart.w - 70., chart.h - 84.);
        Self {
            header,
            stage,
            hint,
            lane,
            meters,
            chart,
            plot,
            controls,
            toolbar,
        }
    }

    pub fn span(self) -> f32 {
        ((self.lane.w - 44.) * 100. / (MAX - MIN)).max(1.)
    }

    fn x(self, value: f32) -> f32 {
        self.lane.x + self.lane.w * 0.5 + (value - 50.) / 100. * self.span()
    }

    pub fn position(self, x: f32) -> f32 {
        ((x - self.x(0.)) * 100. / self.span()).clamp(MIN, MAX)
    }

    pub fn puck(self, value: f32) -> [f32; 2] {
        [
            self.x(value.clamp(MIN, MAX)),
            self.lane.y + self.lane.h * 0.5 - 7.,
        ]
    }
}

fn button(selected: bool) -> ButtonStyle {
    ButtonStyle {
        fill: if selected {
            ORANGE
        } else {
            Color::rgb(0x323945)
        },
        text: if selected { INK } else { TEXT },
        radius: 8.,
        size: 13.,
        bold: selected,
        focus: MINT,
    }
}

fn circle(x: f32, y: f32, r: f32) -> Rect {
    Rect::new(x - r, y - r, r * 2., r * 2.)
}

pub fn draw(app: &Playground, ui: &mut Ui<Command>) {
    let layout = Layout::new(ui.bounds());
    let style = if let Some(system) = ui.system_style() {
        macos::stage(app, layout, ui, system)
    } else {
        portable_stage(app, layout, ui);
        PORTABLE
    };
    chart(&app.motion, layout, ui, style);
    controls(app.motion.pose.tuning, layout.controls, ui, style);
    playback(&app.motion, layout, ui, style);
}

fn portable_stage(app: &Playground, layout: Layout, ui: &mut Ui<Command>) {
    ui.fill(ui.bounds(), BG, 0.);
    let [title, status, reset] = row(layout.header, 16., [Weight(1.), Fixed(135.), Fixed(74.)]);
    ui.label(1, title, "Spring playground", 23., TEXT, true, Align::Left);
    let dot = if app.motion.running() { MINT } else { MUTED };
    ui.fill(circle(status.x + 7., status.y + 18., 3.5), dot, 4.);
    ui.label(
        2,
        Rect::new(status.x + 18., status.y, status.w - 18., status.h),
        app.state(),
        13.,
        TEXT,
        false,
        Align::Left,
    );
    ui.button(3, reset, "Reset", Command::Reset, button(false));

    for panel in [layout.stage, layout.chart, layout.controls] {
        ui.quad(panel, PANEL, 15., 1., EDGE);
    }
    ui.label(
        4,
        layout.hint,
        if app.motion.reduced() {
            "Drag the puck or click to set a target."
        } else {
            "Flick the puck, click a target, or drag across the graph to inspect it."
        },
        13.,
        MUTED,
        false,
        Align::Center,
    );
    track(app, layout, ui, PORTABLE);
    meters(&app.motion, layout.meters, ui, PORTABLE, 20.);
}

fn track(app: &Playground, layout: Layout, ui: &mut Ui<Command>, style: Canvas) {
    let spring = app.motion.pose.spring;
    let [x, y] = layout.puck(spring.value());
    let from = layout.x(0.);
    let to = layout.x(100.);
    let target = layout.x(spring.target());
    ui.fill(
        Rect::new(layout.lane.x + 12., y - 1., layout.lane.w - 24., 2.),
        style.edge,
        1.,
    );
    ui.fill(Rect::new(from, y - 1.5, to - from, 3.), style.track, 1.5);
    if ui.system_style().is_some() {
        ui.fill(
            Rect::new(from.min(x), y - 1.5, (x - from).abs(), 3.),
            style.puck,
            1.5,
        );
    }
    for tick in -5..=25 {
        let value = tick * 5;
        let px = layout.x(value as f32);
        if tick % 5 == 0 {
            ui.fill(Rect::new(px - 0.5, y - 6., 1., 12.), style.muted, 0.);
            ui.text(
                Rect::new(px - 18., y + 21., 36., 15.),
                value.to_string(),
                style.caption,
                style.muted,
                false,
                Align::Center,
            );
        } else {
            ui.fill(Rect::new(px - 0.5, y - 3., 1., 6.), style.tick, 0.);
        }
    }
    ui.quad(circle(target, y, 12.), style.panel, 12., 2., style.target);
    ui.fill(circle(target, y, 4.), style.target, 4.);
    let radius = if app.drag.captured() { 20. } else { 18. };
    ui.fill(
        circle(x, y, radius + 6.),
        style.puck.opacity(0.12),
        radius + 6.,
    );
    ui.quad(circle(x, y, radius), style.puck, radius, 1.5, style.rim);
    for dx in [-3., 3.] {
        for dy in [-5., 0., 5.] {
            ui.fill(circle(x + dx, y + dy, 1.45), INK.opacity(0.7), 1.45);
        }
    }
}

fn meters(motion: &Motion, bounds: Rect, ui: &mut Ui<Command>, style: Canvas, size: f32) {
    let spring = motion.pose.spring;
    let meters = row(bounds, 0., [Weight(1.); 3]);
    let values = [
        (
            "Position",
            format!("{:.1}%", spring.value()),
            style.position,
        ),
        (
            "Velocity",
            format!("{:.1}%/s", spring.velocity()),
            style.text,
        ),
        ("Target", format!("{:.1}%", spring.target()), style.target),
    ];
    for (i, (bounds, (name, value, color))) in meters.into_iter().zip(values).enumerate() {
        if i > 0 {
            ui.fill(
                Rect::new(bounds.x, bounds.y + 4., 1., bounds.h - 8.),
                style.edge,
                0.,
            );
        }
        let [label, number] = column(bounds, 1., [Fixed(16.), Weight(1.)]);
        ui.label(
            5 + i as u32 * 2,
            label,
            name,
            style.caption + 1.,
            style.muted,
            false,
            Align::Center,
        );
        ui.label(
            6 + i as u32 * 2,
            number,
            value,
            size,
            color,
            true,
            Align::Center,
        );
    }
}

fn heading(
    ui: &mut Ui<Command>,
    bounds: Rect,
    id: u32,
    label: &str,
    symbol: &'static str,
    style: Canvas,
) {
    let title = if ui.system_style().is_some() {
        let [icon, text] = row(bounds, 7., [Fixed(18.), Weight(1.)]);
        ui.symbol(Symbol::new(symbol), icon, style.muted);
        text
    } else {
        bounds
    };
    ui.label(
        id,
        title,
        label,
        style.body + 2.,
        style.text,
        true,
        Align::Left,
    );
}

fn chart(motion: &Motion, layout: Layout, ui: &mut Ui<Command>, style: Canvas) {
    let header = Rect::new(
        layout.chart.x + 16.,
        layout.chart.y + 12.,
        layout.chart.w - 32.,
        24.,
    );
    let [title, at] = row(header, 8., [Weight(1.), Fixed(90.)]);
    heading(
        ui,
        title,
        12,
        "Position over time",
        "chart.xyaxis.line",
        style,
    );
    ui.label(
        13,
        at,
        format!("{} ms", motion.cursor.as_millis()),
        style.body,
        style.position,
        true,
        Align::Right,
    );
    let plot = layout.plot;
    // An offscreen inspection can be smaller than the native window minimum.
    if plot.w <= 0. || plot.h <= 0. {
        return;
    }
    let end = motion.duration();
    let y = |value: f32| plot.y + (MAX - value) / (MAX - MIN) * plot.h;
    for value in [0, 50, 100] {
        let py = y(value as f32);
        ui.fill(Rect::new(plot.x, py, plot.w, 1.), style.edge, 0.);
        ui.text(
            Rect::new(plot.x - 40., py - 8., 32., 16.),
            format!("{value}%"),
            style.caption,
            style.muted,
            false,
            Align::Right,
        );
    }
    for i in 0..=4 {
        let fraction = i as f32 / 4.;
        let px = plot.x + plot.w * fraction;
        ui.fill(Rect::new(px, plot.y, 1., plot.h), style.edge, 0.);
        if i % 2 == 0 {
            ui.text(
                Rect::new(px - 23., plot.bottom() + 6., 46., 18.),
                format!("{:.1}s", end.as_secs_f32() * fraction),
                style.caption,
                style.muted,
                false,
                Align::Center,
            );
        }
    }
    let progress = (motion.cursor.as_secs_f32() / end.as_secs_f32()).min(1.);
    let cursor = plot.x + progress * plot.w;
    ui.with_clip(plot, |ui| {
        // Each column joins adjacent samples. Sample at most once per point,
        // independent of the screen's backing scale.
        let columns = plot.w.ceil().clamp(1., 900.) as usize;
        let width = plot.w / columns as f32;
        let mut previous = y(motion.sample(Duration::ZERO).spring.value());
        for i in 0..columns {
            let fraction = (i + 1) as f32 / columns as f32;
            let spring = motion.sample(end.mul_f32(fraction)).spring;
            let px = plot.x + i as f32 * width;
            let py = y(spring.value());
            let color = if px <= cursor {
                style.position
            } else {
                style.position.opacity(0.45)
            };
            ui.fill(
                Rect::new(px, py.min(y(0.)), width, (py - y(0.)).abs()),
                color.opacity(0.1),
                0.,
            );
            if i % 10 < 6 {
                ui.fill(
                    Rect::new(px, y(spring.target()), width, 1.2),
                    style.target.opacity(0.7),
                    0.,
                );
            }
            // Short steps along steep sections avoid a stair-step edge.
            let dots = (py - previous).abs().max(width).ceil().min(16.) as usize;
            for j in 0..dots {
                let t = j as f32 / dots as f32;
                let point = circle(px + width * t, previous + (py - previous) * t, 1.35);
                ui.fill(point, color, 1.35);
            }
            previous = py;
        }
        ui.fill(
            Rect::new(cursor - 0.5, plot.y, 1., plot.h),
            style.text.opacity(0.55),
            0.,
        );
    });
    ui.quad(
        circle(
            cursor,
            y(motion.pose.spring.value()).clamp(plot.y, plot.bottom()),
            5.,
        ),
        style.position,
        5.,
        1.5,
        style.panel,
    );
}

fn controls(tuning: Tuning, bounds: Rect, ui: &mut Ui<Command>, style: Canvas) {
    let area = bounds.inset(15.);
    let gap = ((area.h - 134.) / 4.).clamp(4., 18.);
    let [title, presets, duration, damping, code] = column(
        area,
        gap,
        [Fixed(20.), Fixed(32.), Fixed(32.), Fixed(32.), Fixed(18.)],
    );
    heading(
        ui,
        title,
        14,
        "Spring settings",
        "slider.horizontal.3",
        style,
    );
    let options = [
        (15, "Quick", Command::Preset(Tuning::QUICK)),
        (16, "Smooth", Command::Preset(Tuning::SMOOTH)),
        (17, "Bouncy", Command::Preset(Tuning::BOUNCY)),
    ];
    let selected = options
        .into_iter()
        .find_map(|(id, _, action)| (action == Command::Preset(tuning)).then_some(id));
    if ui.system_style().is_some() {
        ui.segmented(presets, options, selected);
    } else {
        let choices = row(presets, 5., [Weight(1.); 3]);
        for (rect, (id, name, command)) in choices.into_iter().zip(options) {
            ui.button(id, rect, name, command, button(selected == Some(id)));
        }
    }
    for (id, area, label, value, minus, plus, min, max) in [
        (
            20,
            duration,
            "Duration",
            format!("{} ms", tuning.ms),
            Command::Duration(-50),
            Command::Duration(50),
            tuning.ms == 150,
            tuning.ms == 1200,
        ),
        (
            24,
            damping,
            "Damping",
            format!("{:.2}", tuning.damping as f32 / 100.),
            Command::Damping(-5),
            Command::Damping(5),
            tuning.damping == 30,
            tuning.damping == 130,
        ),
    ] {
        let [name, less, readout, more] =
            row(area, 5., [Weight(1.), Fixed(32.), Fixed(68.), Fixed(32.)]);
        ui.label(id, name, label, style.body, style.text, false, Align::Left);
        if ui.system_style().is_some() {
            ui.system_button(
                id + 1,
                less,
                Control::button(format!("Decrease {}", label.to_lowercase()), minus).enabled(!min),
                ButtonFace::Symbol("minus"),
            );
            ui.label(
                id + 2,
                readout,
                value,
                style.body + 1.,
                style.text,
                true,
                Align::Center,
            );
            ui.system_button(
                id + 3,
                more,
                Control::button(format!("Increase {}", label.to_lowercase()), plus).enabled(!max),
                ButtonFace::Symbol("plus"),
            );
        } else {
            ui.button_enabled(id + 1, less, "−", minus, button(false), !min);
            ui.label(id + 2, readout, value, 14., style.text, true, Align::Center);
            ui.button_enabled(id + 3, more, "+", plus, button(false), !max);
        }
    }
    ui.label(
        30,
        code,
        format!(
            "SpringParams::new({:.2}, {:.2})",
            tuning.ms as f32 / 1000.,
            tuning.bounce()
        ),
        style.caption + 1.,
        style.muted,
        false,
        Align::Left,
    );
}

fn playback(motion: &Motion, layout: Layout, ui: &mut Ui<Command>, style: Canvas) {
    let native = ui.system_style().is_some();
    let [reverse, replay, pause, reduce] = if native {
        macos::toolbar(motion, layout, ui, style)
    } else {
        let [reverse, replay, pause, _, reduce] = row(
            layout.toolbar,
            9.,
            [
                Fixed(115.),
                Fixed(122.),
                Fixed(88.),
                Weight(1.),
                Fixed(177.),
            ],
        );

        [reverse, replay, pause, reduce]
    };
    for (id, bounds, label, action, enabled) in [
        (40, reverse, "Reverse", Command::Reverse, true),
        (
            41,
            replay,
            "Replay at ¼×",
            Command::Replay,
            !motion.reduced(),
        ),
        (
            42,
            pause,
            if motion.paused { "Resume" } else { "Pause" },
            Command::Pause,
            motion.running() || motion.paused,
        ),
    ] {
        let primary = action == Command::Reverse;
        if native {
            ui.system_button(
                id,
                bounds,
                Control::button(label, action).enabled(enabled),
                if primary {
                    ButtonFace::Prominent
                } else {
                    ButtonFace::Push
                },
            );
        } else {
            ui.button_enabled(id, bounds, label, action, button(primary), enabled);
        }
    }
    if motion.system_reduce {
        ui.label(
            44,
            reduce,
            "System Reduce Motion is on",
            style.caption + 1.,
            style.muted,
            false,
            Align::Right,
        );
    } else if native {
        ui.system_switch(
            43,
            reduce,
            "Reduce motion",
            motion.reduced(),
            Command::ReduceMotion,
        );
    } else {
        ui.toggle(
            43,
            reduce,
            "Reduce motion",
            motion.reduced(),
            Command::ReduceMotion,
            button(false),
        );
    }
}
