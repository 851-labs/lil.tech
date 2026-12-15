//! The only part of lil-ui that calls a particular operating system.
mod controls;
mod paragraph;

use super::{Window, live::Live};
use crate::{App, DrawOptions, Event, Input, Key, KeyPress, Role, Runtime, Scene};
use lil_macos::{
    access::{self, ViewControl},
    window::{self, Edit, Input as Native, Mode, Response, TextEditor, TextField, WindowOptions},
};
use std::{
    io::{self, Write},
    time::Duration,
};

pub(super) fn run<A: App>(
    options: Window<'_>,
    mut rt: Runtime<A>,
    args: &[&str],
) -> Result<(), String> {
    let mode = match args {
        ["--render", ..] => {
            let scale = if args.get(1) == Some(&"2") { 2 } else { 1 };
            let dark = args.get(2).map(|s| *s == "dark");
            if dark.is_some() && !options.system_style {
                return Err("appearance previews require a system-style window".into());
            }
            return render(&mut rt, scale, options.system_style, dark);
        }
        [.., "--smoke", duration] => Mode::Smoke(
            duration
                .parse()
                .map_err(|_| "expected --smoke followed by a positive duration in milliseconds")?,
        ),
        _ => Mode::Interactive,
    };
    let live = Live::start::<A>(args, window::wake)?;
    let bounds = rt.viewport();
    WindowOptions::new(options.title, bounds.w, bounds.h)
        .min_size(options.minimum.0, options.minimum.1)
        .managed_focus(true)
        .defer_layout_until_frame(true)
        .standard_titlebar(options.system_style && !options.unified)
        .system_editor(options.system_style)
        .run(
            &mut Host {
                app: rt,
                system_style: options.system_style,
                unified: options.unified,
                origin: None,
                live,
                clipboard: matches!(mode, Mode::Interactive).then_some(window::copy_text),
            },
            mode,
        )
}

struct Host<A: App> {
    app: Runtime<A>,
    system_style: bool,
    unified: bool,
    origin: Option<Duration>,
    live: Option<Live>,
    clipboard: Option<fn(&str) -> bool>,
}

impl<A: App> Host<A> {
    // AppKit supplies system uptime. The app's clock starts at zero, including
    // any actions applied before the first event or frame.
    fn elapsed(&mut self, at: Duration) -> Duration {
        at.saturating_sub(*self.origin.get_or_insert(at))
    }

    fn dispatch(&mut self, at: Duration, input: Native, reduce_motion: bool) -> Response {
        let at = self.elapsed(at);
        let rt = &mut self.app;
        rt.set_reduced_motion(reduce_motion);
        if self.system_style
            && matches!(input, Native::Resize { .. })
            && let Some(style) = lil_macos::appearance::Appearance::current()
        {
            rt.set_system_style(Some(style.into()));
        }
        // The first resize also services any call queued before the window
        // was ready to receive wake notifications.
        if matches!(input, Native::Wake | Native::Resize { .. })
            && let Some(live) = &self.live
            && live.dispatch(rt, at, window::editor_is_composing())
        {
            synchronize(rt);
        }
        let drag = matches!(input, Native::Press { y, .. } if
            (self.unified && y < 52.) || (!self.system_style && y < 32.));
        let focus = rt.focused();
        let composing = window::editor_is_composing();
        let search_edit = matches!(input, Native::Edit { field, action: Edit::Changed, .. }
            if rt.system_controls().widget(field) == Some(crate::Widget::Search));
        if let Native::Edit { field, .. } = input
            && focus != Some(field)
        {
            // Accessibility and the cancel button can write to a mounted search
            // cell without focusing it. Keep delayed commands and stale edits
            // out of the current document. Sync once the new text is applied.
            if !search_edit || composing {
                return Response::default();
            }
            rt.input(at, Event::Input(Input::Activate(field)));
        }
        // While the text system owns a marked range only it may commit text.
        // Deferring actions here also prevents switching to another document.
        if composing
            && matches!(
                input,
                Native::Key { .. }
                    | Native::Press { .. }
                    | Native::Release { .. }
                    | Native::ActivateControl(_)
            )
        {
            return Response {
                handled: !matches!(input, Native::ActivateControl(_)),
                redraw: rt.needs_frame(),
                ..Response::default()
            };
        }
        let Some(event) = event(input) else {
            return Response {
                redraw: rt.needs_frame(),
                ..Response::default()
            };
        };
        // A second keystroke can arrive before the next display frame. A
        // command may replace the entire document or clear the same field.
        let sync_when_handled = search_edit
            || matches!(
                event,
                Event::Key(_)
                    | Event::Submit(_)
                    | Event::Input(Input::Activate(_) | Input::Release { .. })
            );
        let activate = matches!(event, Event::Input(Input::Activate(_)));
        // Scrolling a focused row offscreen can change focus. Coalesce the
        // entire update with the frame, including any new or retired views.
        let continuous = matches!(
            event,
            Event::Scroll { .. } | Event::Resize { .. } | Event::Input(Input::Move { .. })
        );
        let reply = rt.input(at, event);
        if !continuous
            && (focus != rt.focused() || activate || (sync_when_handled && reply.handled))
        {
            synchronize(rt);
        }
        if let Some(error) = rt.take_error() {
            eprintln!("{error}");
        }
        Response {
            handled: reply.handled,
            redraw: reply.redraw,
            drag_window: drag && !reply.handled,
            ..Response::default()
        }
    }
}

impl<A: App> window::Window for Host<A> {
    fn input(&mut self, at: Duration, input: Native, reduce_motion: bool) -> Response {
        // Handle requests from controls and live commands before another
        // action can replace them, even when no display frame is needed.
        let response = self.dispatch(at, input, reduce_motion);
        if let Some(write) = self.clipboard
            && let Some(text) = self.app.take_clipboard_text()
            && !write(&text)
        {
            eprintln!("Could not copy text to the clipboard.");
        }
        response
    }

    fn frame(&mut self, at: Duration, width: f32, height: f32) -> (Scene, bool) {
        let at = self.elapsed(at);
        let rt = &mut self.app;
        if self.system_style
            && let Some(palette) = lil_macos::appearance::Appearance::current()
        {
            rt.set_system_style(Some(palette.into()));
        }
        let bounds = rt.viewport();
        if (width, height) != (bounds.w, bounds.h) {
            rt.input(at, Event::Resize { width, height });
        }
        let scene = rt.draw_hosted(
            at,
            DrawOptions {
                native_editors: true,
                paragraph: Some(&mut paragraph::paint),
            },
        );
        synchronize(rt);
        (scene, rt.needs_frame())
    }
}

impl From<lil_macos::appearance::Appearance> for crate::SystemStyle {
    fn from(p: lil_macos::appearance::Appearance) -> Self {
        use lil_macos::appearance::SystemColor::*;
        Self {
            window: p.color(Window),
            content: p.color(Content),
            control: p.color(Control),
            text: p.color(Label),
            secondary: p.color(Secondary),
            separator: p.color(Separator),
            accent: p.color(Accent),
            selection: p.color(Selection),
            selected_text: p.color(SelectedText),
            blue: p.color(Blue),
            green: p.color(Green),
            orange: p.color(Orange),
            purple: p.color(Purple),
            red: p.color(Red),
            yellow: p.color(Yellow),
            focus: p.color(Focus),
            body: p.body,
            caption: p.caption,
            dark: p.dark,
            increase_contrast: p.increase_contrast,
            reduce_transparency: p.reduce_transparency,
        }
    }
}

// A second keystroke or accessibility action can arrive before the next frame.
// During input the host updates state and responders but defers positioning.
fn synchronize<A: App>(rt: &Runtime<A>) {
    editors(rt);
    controls::sync(rt);
    publish_accessibility(rt);
}

fn publish_accessibility<A: App>(rt: &Runtime<A>) {
    let focused = rt.focused();
    let mounted = rt.native_editors().document.map(|e| e.id);
    let controls: Vec<_> = rt
        .elements()
        .iter()
        .filter_map(|e| {
            let (id, name, r) = (e.id, e.label.as_str(), e.bounds);
            // AppKit exposes mounted controls and segments itself.
            if rt.system_controls().widget(id).is_some() {
                return None;
            }
            Some(match e.role {
                Role::Label => ViewControl::label(id, name, r),
                Role::Button => ViewControl::button(id, name, r, e.enabled),
                Role::Toggle { checked } => ViewControl::toggle(id, name, r, checked, e.enabled),
                Role::Choice { selected } => ViewControl::choice(id, name, r, selected, e.enabled),
                Role::Field | Role::Editor if focused == Some(id) || mounted == Some(id) => {
                    return None;
                }
                Role::Field => ViewControl::field(id, name, r, rt.field_value(id)?),
                Role::Editor => ViewControl::button(id, name, r, true),
            })
        })
        .collect();
    access::publish_view_controls(&controls, focused);
}

// Apply padding to the full layout slot. The host clips the resulting
// line box separately, even if only a strip of padding is visible.
fn field_bounds(rect: crate::Rect, style: Option<crate::ButtonStyle>) -> crate::Rect {
    let mut inner = rect.inset(6_f32.min(rect.w.min(rect.h) * 0.25));
    if let Some(style) = style {
        // AppKit places the text at the top of an unbezeled field. Center
        // its line box so text and placeholder stay put when focus changes.
        let h = (style.size * 1.25).round().max(1.).min(inner.h);
        inner.y += ((inner.h - h) / 2.).round();
        inner.h = h;
    }
    inner
}

fn editors<A: App>(rt: &Runtime<A>) {
    let mounted = rt.native_editors();
    let field = mounted
        .field
        .filter(|e| rt.system_controls().widget(e.id).is_none());
    if field.is_none() {
        window::set_field(None);
    }
    if let Some(doc) = mounted.document {
        let editor = TextEditor {
            id: doc.id.try_into().unwrap(),
            bounds: doc.frame,
            text: &doc.text,
            revision: doc.revision,
        };
        if !window::set_editor_clipped(editor, doc.bounds) {
            return;
        }
        window::set_editor_label(&doc.placeholder);
        window::focus_editor(rt.focused() == Some(doc.id));
    } else if !window::set_editor(None) {
        return;
    }
    if let Some(field) = field {
        let id = field.id.try_into().unwrap();
        let input = TextField {
            id,
            bounds: field_bounds(field.frame, field.field_style),
            initial: &field.text,
            placeholder: &field.placeholder,
        };
        window::set_field_clipped(input, field.bounds);
        if let Some(style) = field.field_style {
            window::set_field_style(id, style.text, style.size, style.bold);
        }
    }
}

fn event(input: Native) -> Option<Event> {
    Some(match input {
        Native::Press { x, y } => Event::Input(Input::Press { x, y }),
        Native::Move { x, y, pressed } => Event::Input(Input::Move { x, y, pressed }),
        Native::Release { x, y } => Event::Input(Input::Release { x, y }),
        Native::Cancel => Event::Input(Input::Cancel),
        Native::ActivateControl(id) => Event::Input(Input::Activate(id)),
        Native::Scroll { x, y, delta } => Event::Scroll { x, y, delta },
        Native::Resize { width, height } => Event::Resize { width, height },
        Native::Key {
            key,
            modifiers,
            repeated,
        } => {
            let key = match key {
                9 | 25 => Key::Tab,
                13 | 3 | 10 => Key::Enter,
                32 => Key::Space,
                8 | 127 => Key::Backspace,
                27 => Key::Escape,
                0xf700 => Key::Up,
                0xf701 => Key::Down,
                0xf702 => Key::Left,
                0xf703 => Key::Right,
                0xf728 => Key::Delete,
                0xf729 => Key::Home,
                0xf72b => Key::End,
                0xf72c => Key::PageUp,
                0xf72d => Key::PageDown,
                0 => return None,
                value => Key::Char(char::from_u32(value)?),
            };
            Event::Key(KeyPress {
                key,
                command: modifiers & 1 != 0,
                shift: modifiers & 2 != 0,
                alt: modifiers & 4 != 0,
                control: modifiers & 8 != 0,
                repeated,
            })
        }
        Native::Edit {
            field,
            action,
            text,
        } => match action {
            Edit::Changed => Event::Edit { id: field, text },
            Edit::Submit => Event::Submit(field),
            Edit::Cancel => Event::Key(KeyPress::new(Key::Escape)),
            Edit::Up => Event::Key(KeyPress::new(Key::Up)),
            Edit::Down => Event::Key(KeyPress::new(Key::Down)),
        },
        _ => return None,
    })
}

/// Write a PAM stream. Convert premultiplied BGRA to straight RGBA.
fn render<A: App>(
    rt: &mut Runtime<A>,
    scale: u32,
    system: bool,
    dark: Option<bool>,
) -> Result<(), String> {
    let palette = if system {
        let p = lil_macos::appearance::Appearance::preview(dark)
            .ok_or("AppKit previews require the main thread")?;
        rt.set_system_style(Some(p.into()));
        Some(p)
    } else {
        None
    };
    let opts = DrawOptions {
        native_editors: system && rt.native_editors().field.is_none(),
        paragraph: Some(&mut paragraph::paint),
    };
    let scene = if system {
        rt.draw_hosted(Duration::ZERO, opts)
    } else {
        rt.draw_with(Duration::ZERO, opts)
    };
    let mut image = lil_macos::Renderer::new()?.offscreen(&scene, scale as f32)?;
    if let Some(p) = palette {
        let editor = rt
            .native_editors()
            .document
            .map(|e| (e.frame, e.text.as_str(), e.bounds));
        lil_macos::controls::paint_preview_clipped(
            &mut image,
            scale,
            p.dark,
            &controls::views(rt),
            editor,
            |id| rt.system_controls().clip(id),
        )?;
    }
    for pixel in image.pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha < 255 {
            for v in &mut pixel[..3] {
                *v = ((u32::from(*v) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR",
        image.width, image.height
    )
    .and_then(|_| out.write_all(&image.pixels))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ui;
    use window::Window as _;

    #[test]
    fn copy_requests_are_serviced_once_on_input_only_with_a_writer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static WRITES: AtomicUsize = AtomicUsize::new(0);
        const CODE: &str = "fn main() {\n    // 東京\n}\n";

        struct Example(Option<String>);
        impl App for Example {
            type Action = ();
            fn view(&self, ui: &mut Ui<()>) {
                ui.button(1, ui.bounds(), "Copy", (), Default::default());
            }
            fn update(&mut self, (): ()) -> Result<(), String> {
                self.0 = Some(CODE.into());
                Ok(())
            }
            fn take_clipboard_text(&mut self) -> Option<String> {
                self.0.take()
            }
        }
        let mut host = Host {
            app: Runtime::new(Example(None), 100., 40.),
            system_style: false,
            unified: false,
            origin: None,
            live: None,
            clipboard: None,
        };
        let now = Duration::ZERO;
        assert!(host.input(now, Native::ActivateControl(1), false).handled);
        host.frame(now, 100., 40.);
        assert_eq!(host.app.take_clipboard_text().as_deref(), Some(CODE));
        host.clipboard = Some(|text| {
            assert_eq!(text, CODE);
            WRITES.fetch_add(1, Ordering::Relaxed);
            true
        });
        for count in 1..=2 {
            assert!(host.input(now, Native::ActivateControl(1), false).handled);
            assert_eq!(WRITES.load(Ordering::Relaxed), count);
        }
        host.input(now, Native::Wake, false);
        host.frame(now, 100., 40.);
        assert_eq!(WRITES.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn field_padding_leaves_space_inside_small_slots() {
        use crate::Rect;
        let full = Rect::new(10., 8., 160., 36.);
        assert_eq!(field_bounds(full, None), full.inset(6.));
        let style = Some(crate::ButtonStyle::default());
        let inner = field_bounds(full, style);
        assert_eq!(inner.y + inner.h / 2., full.y + full.h / 2.);
        for (w, h) in [(160., 2.), (0.5, 36.), (12., 12.)] {
            let strip = Rect::new(16., 16., w, h);
            let native = field_bounds(strip, style);
            assert_eq!(strip.intersection(native), Some(native));
        }
    }

    #[test]
    fn a_clip_changes_visible_editor_bounds_without_resizing_native_text() {
        use crate::Rect;
        struct Form {
            field: Rect,
            document: Rect,
            clip: Rect,
        }
        impl App for Form {
            type Action = ();
            fn view(&self, ui: &mut Ui<()>) {
                ui.with_clip(self.clip, |ui| {
                    ui.field(1, self.field, "Heading", "Title");
                    ui.editor(2, self.document, "Text", "Body");
                });
            }
            fn update(&mut self, (): ()) -> Result<(), String> {
                Ok(())
            }
        }
        let form = Form {
            field: Rect::new(20., 10., 250., 36.),
            document: Rect::new(20., 60., 250., 160.),
            clip: Rect::new(60., 45., 150., 95.),
        };
        let mut rt = Runtime::new(form, 300., 240.);
        rt.input(Duration::ZERO, Event::Input(Input::Activate(1)));
        let editors = rt.native_editors();
        let field = editors.field.unwrap();
        let document = editors.document.unwrap();
        assert_eq!(field.frame, rt.model().field);
        assert_eq!(field.bounds, Rect::new(60., 45., 150., 1.));
        // Only padding is visible. The text must stay above the viewport.
        let line = field_bounds(field.frame, field.field_style);
        assert!(line.intersection(field.bounds).is_none());
        assert_eq!(document.frame, rt.model().document);
        assert_eq!(document.bounds, Rect::new(60., 60., 150., 80.));
    }

    #[derive(Default)]
    struct Timer(Duration);
    impl App for Timer {
        type Action = ();
        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }
        fn view(&self, _: &mut Ui<()>) {}
        fn animate(&mut self, at: Duration, _: bool) -> bool {
            self.0 = at;
            false
        }
    }

    #[test]
    fn a_unified_header_drags_only_in_its_top_strip() {
        let mut host = Host {
            app: Runtime::new(Timer::default(), 300., 160.),
            system_style: true,
            unified: true,
            origin: None,
            live: None,
            clipboard: None,
        };
        let press = |host: &mut Host<Timer>, y| {
            host.input(Duration::ZERO, Native::Press { x: 120., y }, false)
                .drag_window
        };
        assert!(press(&mut host, 46.));
        assert!(!press(&mut host, 52.));
        host.unified = false;
        assert!(!press(&mut host, 16.));
        host.system_style = false;
        assert!(press(&mut host, 16.));
        assert!(!press(&mut host, 32.));
    }

    #[test]
    fn input_and_frames_share_a_clock_relative_to_launch() {
        let mut host = Host {
            app: Runtime::new(Timer::default(), 100., 80.),
            system_style: false,
            unified: false,
            origin: None,
            live: None,
            clipboard: None,
        };
        let uptime = Duration::from_secs(48_000);
        host.input(uptime, Native::Cancel, false);
        assert_eq!(host.app.model().0, Duration::ZERO);
        let gap = Duration::from_millis(65);
        host.frame(uptime + gap, 100., 80.);
        assert_eq!(host.app.model().0, gap);
    }
}
