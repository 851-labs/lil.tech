//! Isolated specimens with a title, live example and a matching Rust fragment.
use crate::{Command, Page, Playground};
use lil_ui::layout::{
    Track::{Fixed, Weight},
    column, row,
};
use lil_ui::{
    Align, ButtonFace, Color, Control, Decoration, Icon, Rect, Symbol, SymbolWeight, SystemStyle,
    Tint, Ui,
};

mod appearance;
mod controls;
mod menus;
pub(crate) mod text;

pub struct Case {
    pub title: &'static str,
    pub hint: &'static str,
    pub height: f32,
    pub code: &'static str,
    pub field: Option<u32>,
}

impl Case {
    pub const TOP: f32 = 10.;
    pub const INSET: f32 = 12.;

    const fn new(title: &'static str, height: f32, code: &'static str) -> Self {
        Self {
            title,
            hint: "",
            height,
            code,
            field: None,
        }
    }

    const fn hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    pub fn header_height(&self) -> f32 {
        if self.hint.is_empty() { 30. } else { 52. }
    }

    const fn input(mut self, id: u32) -> Self {
        self.field = Some(id);
        self
    }

    pub fn source_height(&self) -> f32 {
        self.code.lines().count() as f32 * 18. + 20.
    }

    pub fn sample_height(&self) -> f32 {
        self.height + 2. * Self::INSET
    }

    pub fn stride(&self) -> f32 {
        // Title, padded specimen, source, then space before the next heading.
        self.header_height() + self.sample_height() + self.source_height() + 24.
    }
}

pub fn draw(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    use Page::*;
    match app.page {
        Buttons | Switches | Segments | Glass => controls::draw(app, ui, area, s, index),
        Menus => menus::draw(app, ui, area, s, index),
        Fields | Search | Editor => text::draw(app, ui, area, s, index),
        Symbols | Colors | Typography => appearance::draw(app, ui, area, s, index),
        Custom => custom(app, ui, area, s, index),
        Window => window(app, ui, area, s, index),
    }
}

pub fn cases(page: Page) -> &'static [Case] {
    use Page::*;
    match page {
        Buttons | Switches | Segments | Glass => controls::cases(page),
        Menus => menus::cases(page),
        Fields | Search | Editor => text::cases(page),
        Symbols | Colors | Typography => appearance::cases(page),
        Custom => CUSTOM,
        Window => WINDOW,
    }
}

fn centered(area: Rect, width: f32, height: f32) -> Rect {
    let w = area.w.min(width);
    let h = area.h.min(height);
    Rect::new(
        area.x + ((area.w - w) / 2.).floor(),
        area.y + ((area.h - h) / 2.).floor(),
        w,
        h,
    )
}

const CUSTOM: &[Case] = &[
    Case::new(
        "Hover, press and keyboard focus",
        54.,
        r#"let button = Control::button(label, action)
    .enabled(enabled);
ui.custom(id, r, button, move |scene, state| {
    let w = if state.input.focused { 2. } else { 0. };
    let fill = state.background(s.selection);
    scene.quad(r, fill, 10., w, s.focus);
    scene.text(r, label.as_str(), s.body, ink, true,
        Align::Center);
});"#,
    )
    .hint("Press the left button and drag outside it before releasing to cancel."),
    Case::new(
        "Single choice with deselection",
        48.,
        r#"let selected = value == n;
let next = if selected { 0 } else { n };
let pick = Command::Select(Page::Custom, next);
let choice = Control::choice(label, selected, pick);
ui.custom(id, cell, choice, draw_option);"#,
    )
    .hint("Choose a rating. Choose the same number again to clear it."),
    Case::new(
        "Toggle with a custom indicator",
        56.,
        r#"let next = Command::Set(77, usize::from(!checked));
let toggle = Control::toggle("Bold", checked, next);
ui.custom(77, cell, toggle, draw_toggle);"#,
    )
    .hint("The toggle draws its label in bold when it's on."),
];

fn custom(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    match index {
        0 => {
            let group = centered(area, 328., 40.);
            let [left, right] = row(group, 14., [Weight(1.); 2]);
            for (id, r, enabled) in [(70, left, true), (78, right, false)] {
                let count = app.get(id);
                let label = if enabled {
                    format!("Press  ·  {count}")
                } else {
                    "Disabled".into()
                };
                let button =
                    Control::button(label.clone(), Command::Set(id, count + 1)).enabled(enabled);
                ui.custom(id, r, button, move |scene, state| {
                    let w = if state.input.focused { 2. } else { 0. };
                    let fill = state.background(s.selection);
                    let ink = if enabled {
                        s.selected_text
                    } else {
                        s.selected_text.opacity(0.6)
                    };
                    scene.quad(r, fill, 10., w, s.focus);
                    scene.text(r, label.as_str(), s.body, ink, true, Align::Center);
                });
            }
        }
        1 => {
            let value = app.variant(Page::Custom);
            let group = centered(area, 276., 44.);
            for (i, r) in row(group, 10., [Weight(1.); 5]).into_iter().enumerate() {
                let n = i + 1;
                let selected = value == n;
                let pick = Command::Select(Page::Custom, if selected { 0 } else { n });
                let choice = Control::choice(format!("{n} out of 5"), selected, pick);
                ui.custom(71 + i as u32, r, choice, move |scene, state| {
                    let w = if state.input.focused { 2. } else { 0. };
                    let base = if selected {
                        s.selection
                    } else {
                        s.control.mix(s.text, 0.08)
                    };
                    let text = if selected { s.selected_text } else { s.text };
                    scene.quad(r, state.background(base), 22., w, s.focus);
                    scene.text(r, n.to_string(), s.body, text, selected, Align::Center);
                });
            }
        }
        2 => {
            let checked = app.get(77) == 1;
            let action = Command::Set(77, usize::from(!checked));
            let toggle = Control::toggle("Bold", checked, action);
            let r = centered(area, 128., 40.);
            ui.custom(77, r, toggle, move |scene, state| {
                let fill = if checked {
                    s.selection
                } else {
                    s.control.mix(s.text, 0.08)
                };
                let tint = if checked { s.selected_text } else { s.text };
                let w = if state.input.focused { 2. } else { 0. };
                scene.quad(r, state.background(fill), 10., w, s.focus);
                scene.text(r, "Bold", 16., tint, checked, Align::Center);
            });
        }
        _ => unreachable!(),
    }
}

const WINDOW: &[Case] = &[
    Case::new(
        "Standard and unified title bars",
        110.,
        r#"let win = Window::new("Example", 980., 680.);
let win = if unified {
    win.unified_titlebar()
} else {
    win.system_style()
};"#,
    )
    .hint("The shaded area shows where your app can draw in each title bar style."),
    Case::new(
        "Window size and minimum bounds",
        48.,
        r#"Window::new("UI Playground", 980., 680.)
    .unified_titlebar()
    .min_size(780., 570.)
    .run(app)"#,
    )
    .hint("Resize this window. Its minimum size is 780 × 570 points."),
    Case::new(
        "Appearance and accessibility settings",
        130.,
        r#"if let Some(s) = ui.system_style() {
    let dark = s.dark;
    let contrast = s.increase_contrast;
    let opaque = s.reduce_transparency;
}
// App::animate receives the Reduce Motion flag."#,
    )
    .hint("These values follow the current macOS display settings."),
];

fn window(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let unified = app.variant(Page::Window) == 1;
    let bounds = ui.bounds();
    if index == 1 {
        let dimensions = format!("{:.0} × {:.0} pt", bounds.w, bounds.h);
        ui.label(84, area, dimensions, 20., s.text, true, Align::Center);
        return;
    }
    if index == 2 {
        let flag = |enabled| if enabled { "On" } else { "Off" };
        let properties = [
            ("Appearance", if s.dark { "Dark" } else { "Light" }),
            ("Increase Contrast", flag(s.increase_contrast)),
            ("Reduce Motion", flag(app.reduced_motion)),
            ("Reduce Transparency", flag(s.reduce_transparency)),
        ];
        let list = centered(area, 410., area.h);
        for (i, (r, (label, value))) in column(list, 0., [Weight(1.); 4])
            .into_iter()
            .zip(properties)
            .enumerate()
        {
            let [name, text] = row(r, 4., [Weight(1.), Fixed(60.)]);
            if i > 0 {
                ui.fill(Rect { h: 1., ..r }, s.separator, 0.);
            }
            ui.label(
                85 + 2 * i as u32,
                name,
                label,
                s.body,
                s.secondary,
                false,
                Align::Left,
            );
            ui.label(
                86 + 2 * i as u32,
                text,
                value,
                s.body,
                s.text,
                true,
                Align::Right,
            );
        }
        return;
    }

    let [left, diagram] = row(centered(area, 580., area.h), 22., [Fixed(206.), Weight(1.)]);
    ui.segmented(
        centered(left, left.w, 32.),
        [
            (80, "Standard", Command::Select(Page::Window, 0)),
            (81, "Unified", Command::Select(Page::Window, 1)),
        ],
        Some(80 + u32::from(unified)),
    );
    let tint = s.control.mix(s.accent, if s.dark { 0.32 } else { 0.16 });
    ui.quad(diagram, tint, 12., 1., s.separator);
    let title = Rect { h: 38., ..diagram };
    if !unified {
        ui.with_clip(title, |ui| ui.quad(diagram, s.window, 12., 1., s.separator));
        ui.fill(
            Rect::new(title.x, title.bottom(), title.w, 1.),
            s.separator,
            0.,
        );
    }
    let top = if unified { diagram.y } else { title.bottom() };
    let content = Rect::new(diagram.x, top, diagram.w, diagram.bottom() - top);
    ui.label(
        82,
        content,
        "Content area",
        s.body,
        s.text,
        true,
        Align::Center,
    );
    for (i, color) in [s.red, s.yellow, s.green].into_iter().enumerate() {
        ui.fill(
            Rect::new(title.x + 12. + 18. * i as f32, title.y + 14., 12., 12.),
            color,
            6.,
        );
    }
}
