use std::time::Duration;

use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{Align, ButtonStyle, Color, Rect, Ui};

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
    stage(app, layout, ui);
    chart(&app.motion, layout, ui);
    controls(app.motion.pose.tuning, layout.controls, ui);

    let motion = &app.motion;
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
    ui.button(40, reverse, "Reverse", Command::Reverse, button(true));
    ui.button_enabled(
        41,
        replay,
        "Replay at ¼×",
        Command::Replay,
        button(false),
        !motion.reduced(),
    );
    ui.button_enabled(
        42,
        pause,
        if motion.paused { "Resume" } else { "Pause" },
        Command::Pause,
        button(false),
        motion.running() || motion.paused,
    );
    if motion.system_reduce {
        ui.label(
            44,
            reduce,
            "System Reduce Motion is on",
            12.,
            MUTED,
            false,
            Align::Right,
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

fn stage(app: &Playground, layout: Layout, ui: &mut Ui<Command>) {
    let spring = app.motion.pose.spring;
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
    let [x, y] = layout.puck(spring.value());
    let from = layout.x(0.);
    let to = layout.x(100.);
    let target = layout.x(spring.target());
    ui.fill(
        Rect::new(layout.lane.x + 12., y - 1., layout.lane.w - 24., 2.),
        EDGE,
        1.,
    );
    ui.fill(
        Rect::new(from, y - 1.5, to - from, 3.),
        Color::rgb(0x495466),
        1.5,
    );
    for tick in -5..=25 {
        let value = tick * 5;
        let px = layout.x(value as f32);
        if tick % 5 == 0 {
            ui.fill(Rect::new(px - 0.5, y - 6., 1., 12.), MUTED, 0.);
            ui.text(
                Rect::new(px - 18., y + 21., 36., 15.),
                value.to_string(),
                11.,
                MUTED,
                false,
                Align::Center,
            );
        } else {
            ui.fill(
                Rect::new(px - 0.5, y - 3., 1., 6.),
                Color::rgb(0x525c6c),
                0.,
            );
        }
    }
    ui.quad(circle(target, y, 12.), PANEL, 12., 2., MINT);
    ui.fill(circle(target, y, 4.), MINT, 4.);
    let radius = if app.drag.captured() { 20. } else { 18. };
    ui.fill(circle(x, y, radius + 6.), ORANGE.opacity(0.12), radius + 6.);
    ui.quad(
        circle(x, y, radius),
        ORANGE,
        radius,
        1.5,
        Color::rgb(0xffd4ac),
    );
    for dx in [-3., 3.] {
        for dy in [-5., 0., 5.] {
            ui.fill(circle(x + dx, y + dy, 1.45), INK.opacity(0.7), 1.45);
        }
    }

    let meters = row(layout.meters, 0., [Weight(1.); 3]);
    let values = [
        ("Position", format!("{:.1}%", spring.value()), ORANGE),
        ("Velocity", format!("{:.1}%/s", spring.velocity()), TEXT),
        ("Target", format!("{:.1}%", spring.target()), MINT),
    ];
    for (i, (bounds, (name, value, color))) in meters.into_iter().zip(values).enumerate() {
        if i > 0 {
            ui.fill(
                Rect::new(bounds.x, bounds.y + 4., 1., bounds.h - 8.),
                EDGE,
                0.,
            );
        }
        let [label, number] = column(bounds, 1., [Fixed(16.), Weight(1.)]);
        ui.label(
            5 + i as u32 * 2,
            label,
            name,
            12.,
            MUTED,
            false,
            Align::Center,
        );
        ui.label(
            6 + i as u32 * 2,
            number,
            value,
            20.,
            color,
            true,
            Align::Center,
        );
    }
}

fn chart(motion: &Motion, layout: Layout, ui: &mut Ui<Command>) {
    let header = Rect::new(
        layout.chart.x + 16.,
        layout.chart.y + 12.,
        layout.chart.w - 32.,
        24.,
    );
    let [title, at] = row(header, 8., [Weight(1.), Fixed(90.)]);
    ui.label(
        12,
        title,
        "Position over time",
        15.,
        TEXT,
        true,
        Align::Left,
    );
    ui.label(
        13,
        at,
        format!("{} ms", motion.cursor.as_millis()),
        13.,
        ORANGE,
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
        ui.fill(Rect::new(plot.x, py, plot.w, 1.), EDGE, 0.);
        ui.text(
            Rect::new(plot.x - 40., py - 8., 32., 16.),
            format!("{value}%"),
            11.,
            MUTED,
            false,
            Align::Right,
        );
    }
    for i in 0..=4 {
        let fraction = i as f32 / 4.;
        let px = plot.x + plot.w * fraction;
        ui.fill(Rect::new(px, plot.y, 1., plot.h), EDGE, 0.);
        if i % 2 == 0 {
            ui.text(
                Rect::new(px - 23., plot.bottom() + 6., 46., 18.),
                format!("{:.1}s", end.as_secs_f32() * fraction),
                11.,
                MUTED,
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
                ORANGE
            } else {
                ORANGE.opacity(0.45)
            };
            ui.fill(
                Rect::new(px, py.min(y(0.)), width, (py - y(0.)).abs()),
                color.opacity(0.1),
                0.,
            );
            if i % 10 < 6 {
                ui.fill(
                    Rect::new(px, y(spring.target()), width, 1.2),
                    MINT.opacity(0.7),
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
            TEXT.opacity(0.55),
            0.,
        );
    });
    ui.quad(
        circle(
            cursor,
            y(motion.pose.spring.value()).clamp(plot.y, plot.bottom()),
            5.,
        ),
        ORANGE,
        5.,
        1.5,
        PANEL,
    );
}

fn controls(tuning: Tuning, bounds: Rect, ui: &mut Ui<Command>) {
    let area = bounds.inset(15.);
    let gap = ((area.h - 134.) / 4.).clamp(4., 18.);
    let [title, presets, duration, damping, code] = column(
        area,
        gap,
        [Fixed(20.), Fixed(32.), Fixed(32.), Fixed(32.), Fixed(18.)],
    );
    ui.label(14, title, "Spring settings", 15., TEXT, true, Align::Left);
    let choices = row(presets, 5., [Weight(1.); 3]);
    for (i, (name, option)) in [
        ("Quick", Tuning::QUICK),
        ("Smooth", Tuning::SMOOTH),
        ("Bouncy", Tuning::BOUNCY),
    ]
    .into_iter()
    .enumerate()
    {
        ui.button(
            15 + i as u32,
            choices[i],
            name,
            Command::Preset(option),
            button(tuning == option),
        );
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
        ui.label(id, name, label, 13., TEXT, false, Align::Left);
        ui.button_enabled(id + 1, less, "−", minus, button(false), !min);
        ui.label(id + 2, readout, value, 14., TEXT, true, Align::Center);
        ui.button_enabled(id + 3, more, "+", plus, button(false), !max);
    }
    ui.label(
        30,
        code,
        format!(
            "SpringParams::new({:.2}, {:.2})",
            tuning.ms as f32 / 1000.,
            tuning.bounce()
        ),
        12.,
        MUTED,
        false,
        Align::Left,
    );
}
