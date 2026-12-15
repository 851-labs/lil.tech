use crate::{Align, Color, Rect, Scene, scene::TextOverflow};
use lil_input::{Buttons, Target};
use lil_motion::Animations;
use std::collections::HashSet;

/// Optional multiline text painter for an offscreen preview.
pub(crate) type PaintParagraph = fn(&mut Scene, Rect, &str, f32, Color, f32);

/// A semantic description shared by native accessibility and headless inspection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Label,
    Button,
    Toggle { checked: bool },
    Choice { selected: bool },
    Field,
    Editor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub id: u32,
    pub role: Role,
    /// The visible part of the control, after ancestor clips.
    pub bounds: Rect,
    /// Editors expose their accessible name, never their contents.
    pub label: String,
    pub enabled: bool,
}

/// Style for buttons, toggles and fields. The focus color also fills a checked switch.
#[derive(Clone, Copy, Debug)]
pub struct ButtonStyle {
    pub fill: Color,
    pub text: Color,
    pub focus: Color,
    pub radius: f32,
    pub size: f32,
    pub bold: bool,
}

impl Default for ButtonStyle {
    fn default() -> Self {
        Self {
            fill: Color::rgb(0x303642),
            text: Color::rgb(0xf4f7fa),
            focus: Color::rgb(0x66aaff),
            radius: 8.,
            size: 14.,
            bold: false,
        }
    }
}

pub(crate) struct Editor {
    pub id: u32,
    pub bounds: Rect,
    pub text: String,
    pub placeholder: String,
    pub multiline: bool,
    pub revision: u64,
}

// Store geometry separately from the per-frame interaction styles. Only the latter
// change when a pointer moves from one button to another.
enum Paint {
    Quad(Color, f32, f32, Color),
    Text(String, f32, Color, bool, Align, TextOverflow),
    Control(usize, ButtonStyle),
    Icon(crate::Icon, Color),
}

struct Item {
    rect: Rect,
    clip: Rect,
    paint: Paint,
}

/// One description of the current app view. Nest components by passing `&mut Ui`
/// and a rectangle to ordinary functions. IDs in a view must be unique and nonzero.
pub struct Ui<A> {
    bounds: Rect,
    clip: Rect,
    ids: HashSet<u32>,
    items: Vec<Item>,
    pub(crate) elements: Vec<Element>,
    pub(crate) targets: Vec<Target>,
    pub(crate) actions: Vec<(u32, A)>,
    pub(crate) editors: Vec<Editor>,
}

impl<A> Ui<A> {
    pub(crate) fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            clip: bounds,
            ids: HashSet::new(),
            items: vec![],
            elements: vec![],
            targets: vec![],
            actions: vec![],
            editors: vec![],
        }
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    pub(crate) fn has_id(&self, id: u32) -> bool {
        self.ids.contains(&id)
    }

    /// Restrict both input and paint while keeping the original text alignment.
    pub fn with_clip(&mut self, bounds: Rect, draw: impl FnOnce(&mut Self)) {
        let previous = self.clip;
        if let Some(clip) = previous.intersection(bounds) {
            self.clip = clip;
            draw(self);
            self.clip = previous;
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Color, radius: f32) {
        self.quad(rect, color, radius, 0., Color::TRANSPARENT);
    }

    pub fn quad(&mut self, rect: Rect, fill: Color, radius: f32, border: f32, stroke: Color) {
        self.push(rect, Paint::Quad(fill, radius, border, stroke));
    }

    pub fn icon(&mut self, icon: crate::Icon, bounds: Rect, color: Color) {
        self.push(bounds, Paint::Icon(icon, color));
    }

    /// Decorative text. Use [Self::label] for values a screen reader should announce.
    pub fn text(
        &mut self,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
    ) {
        self.push(
            rect,
            Paint::Text(text.into(), size, color, bold, align, TextOverflow::Clip),
        );
    }

    /// Let the host measure a string, adding an ellipsis if it is too wide.
    /// The scene keeps the full text so another backend can use its own fonts.
    pub fn ellipsized_text(
        &mut self,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
    ) {
        self.push(
            rect,
            Paint::Text(
                text.into(),
                size,
                color,
                bold,
                align,
                TextOverflow::Ellipsis,
            ),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn label(
        &mut self,
        id: u32,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
    ) {
        let text = text.into();
        if self
            .element(id, rect, text.clone(), Role::Label, true)
            .is_some()
        {
            self.text(rect, text, size, color, bold, align);
        }
    }

    pub fn button(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        action: A,
        style: ButtonStyle,
    ) {
        self.button_enabled(id, rect, label, action, style, true);
    }

    pub fn button_enabled(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        action: A,
        style: ButtonStyle,
        enabled: bool,
    ) {
        if let Some(index) = self.element(id, rect, label.into(), Role::Button, enabled) {
            self.actions.push((id, action));
            self.push(rect, Paint::Control(index, style));
        }
    }

    pub fn toggle(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        checked: bool,
        action: A,
        style: ButtonStyle,
    ) {
        if let Some(index) = self.element(id, rect, label.into(), Role::Toggle { checked }, true) {
            self.actions.push((id, action));
            self.push(rect, Paint::Control(index, style));
        }
    }

    /// One option in a single-selection group. Use a shared model value to
    /// decide which option is selected, and an action that sets that value.
    /// Selection swaps the fill and text colors and adds a visual checkmark.
    /// Use contrasting, opaque colors and a distinct focus color.
    pub fn choice(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        selected: bool,
        action: A,
        mut style: ButtonStyle,
    ) {
        if let Some(index) = self.element(id, rect, label.into(), Role::Choice { selected }, true) {
            if selected {
                std::mem::swap(&mut style.fill, &mut style.text);
            }
            self.actions.push((id, action));
            self.push(rect, Paint::Control(index, style));
        }
    }

    pub fn field(
        &mut self,
        id: u32,
        rect: Rect,
        value: impl Into<String>,
        placeholder: impl Into<String>,
    ) {
        self.field_styled(id, rect, value, placeholder, ButtonStyle::default());
    }

    /// Present a single-line editor. The placeholder doubles as its accessible name.
    pub fn field_styled(
        &mut self,
        id: u32,
        rect: Rect,
        value: impl Into<String>,
        placeholder: impl Into<String>,
        style: ButtonStyle,
    ) {
        self.edit(
            Editor {
                id,
                bounds: rect,
                text: value.into(),
                placeholder: placeholder.into(),
                multiline: false,
                revision: 0,
            },
            style,
        );
    }

    /// A multiline plain-text document. Use a stable ID per document. On macOS
    /// one document at a time owns the native text view, including its undo stack.
    /// Supply a short accessible name as the placeholder. With multiple visible
    /// documents, the focused document takes priority over the first.
    pub fn editor(
        &mut self,
        id: u32,
        rect: Rect,
        value: impl Into<String>,
        placeholder: impl Into<String>,
    ) {
        self.editor_versioned(id, rect, value, placeholder, 0);
    }

    /// Increment `revision` only when replacing the document from outside the
    /// editor. Ordinary keystrokes and resizes keep the current undo history.
    pub fn editor_versioned(
        &mut self,
        id: u32,
        rect: Rect,
        value: impl Into<String>,
        placeholder: impl Into<String>,
        revision: u64,
    ) {
        self.edit(
            Editor {
                id,
                bounds: rect,
                text: value.into(),
                placeholder: placeholder.into(),
                multiline: true,
                revision,
            },
            ButtonStyle {
                fill: Color::rgb(0x17181f),
                radius: 0.,
                size: 16.,
                ..ButtonStyle::default()
            },
        );
    }

    fn edit(&mut self, mut editor: Editor, style: ButtonStyle) {
        let rect = editor.bounds;
        let role = if editor.multiline {
            Role::Editor
        } else {
            Role::Field
        };
        if let Some(index) = self.element(editor.id, rect, editor.placeholder.clone(), role, true) {
            editor.bounds = self.elements[index].bounds;
            self.editors.push(editor);
            self.push(rect, Paint::Control(index, style));
        }
    }

    fn element(
        &mut self,
        id: u32,
        rect: Rect,
        label: String,
        role: Role,
        enabled: bool,
    ) -> Option<usize> {
        let bounds = rect.intersection(self.clip)?;
        assert!(
            id != 0 && self.ids.insert(id),
            "expected a unique, nonzero control id, got {id}"
        );
        if role != Role::Label {
            self.targets.push(Target {
                id,
                bounds,
                disabled: !enabled,
            });
        }
        let index = self.elements.len();
        self.elements.push(Element {
            id,
            role,
            bounds,
            label,
            enabled,
        });
        Some(index)
    }

    fn push(&mut self, rect: Rect, paint: Paint) {
        if let Some(clip) = self.clip.intersection(rect) {
            self.items.push(Item { rect, clip, paint });
        }
    }

    pub(crate) fn editor_for(&self, id: u32) -> Option<&Editor> {
        self.editors.iter().find(|e| e.id == id)
    }

    // The native host has one scrollable text view. Leave it attached when a
    // toolbar action takes focus so AppKit retains its insertion point and undo.
    pub(crate) fn document(&self, focused: Option<u32>) -> Option<&Editor> {
        focused
            .and_then(|id| self.editor_for(id))
            .filter(|e| e.multiline)
            .or_else(|| self.editors.iter().find(|e| e.multiline))
    }

    pub(crate) fn paint(
        &self,
        buttons: &Buttons,
        motion: &Animations<u32>,
        native: bool,
        paragraph: Option<PaintParagraph>,
    ) -> Scene {
        let mut scene = Scene::new(self.bounds);
        let mounted = self.document(buttons.focused()).map(|e| e.id);
        for item in &self.items {
            let r = item.rect;
            scene.with_clip(item.clip, |s| match &item.paint {
                Paint::Quad(c, radius, border, stroke) => s.quad(r, *c, *radius, *border, *stroke),
                Paint::Text(t, size, c, bold, align, overflow) => {
                    s.text_with_overflow(r, t, *size, *c, *bold, *align, *overflow)
                }
                Paint::Icon(icon, c) => s.icon(*icon, r, *c),
                Paint::Control(index, style) => {
                    let el = &self.elements[*index];
                    let focused = buttons.focused() == Some(el.id);
                    let ease = motion.value(&el.id);
                    let mut fill = style.fill;
                    if ease > 0. {
                        fill = fill.mix(Color::rgb(0xffffff).opacity(fill.a), ease);
                    } else if ease < 0. {
                        fill = fill.mix(Color::rgb(0).opacity(fill.a), -ease);
                    }
                    let alpha = if el.enabled { 1. } else { 0.44 };
                    let text = style.text.opacity(alpha);
                    s.quad(
                        r,
                        fill.opacity(alpha),
                        style.radius,
                        if focused { 2. } else { 0. },
                        style.focus,
                    );
                    match el.role {
                        Role::Label => unreachable!(),
                        Role::Choice { selected: true } => s.text(
                            r,
                            format!("✓ {}", el.label),
                            style.size,
                            text,
                            style.bold,
                            Align::Center,
                        ),
                        Role::Button | Role::Choice { selected: false } => {
                            s.text(r, &el.label, style.size, text, style.bold, Align::Center)
                        }
                        Role::Toggle { checked } => {
                            let margin = 12_f32.min(r.w * 0.05);
                            let h = (r.h - 6.).clamp(0., 21.).min(r.w / 3.);
                            let w = h * 1.71;
                            let track =
                                Rect::new(r.right() - margin - w, r.y + (r.h - h) * 0.5, w, h);
                            let x = if checked { track.right() - h } else { track.x };
                            let thumb = Rect::new(x, track.y, h, h).inset(2.);
                            s.quad(
                                track,
                                if checked {
                                    style.focus
                                } else {
                                    text.opacity(0.31)
                                },
                                h / 2.,
                                0.,
                                Color::TRANSPARENT,
                            );
                            let ink = if checked
                                && style.focus.r + 2. * style.focus.g + style.focus.b > 2.4
                            {
                                Color::rgb(0x15202e)
                            } else {
                                Color::rgb(0xffffff)
                            };
                            s.quad(thumb, ink, h / 2., 0., Color::TRANSPARENT);
                            let label = Rect::new(r.x + margin, r.y, r.w - 3. * margin - w, r.h);
                            s.text(label, &el.label, style.size, text, style.bold, Align::Left);
                        }
                        Role::Field | Role::Editor => {
                            let editor = self.editor_for(el.id).unwrap();
                            if native && (focused || mounted == Some(el.id)) {
                                return;
                            }
                            let (value, color) = if editor.text.is_empty() {
                                (&editor.placeholder, text.opacity(0.55))
                            } else {
                                (&editor.text, text)
                            };
                            if editor.multiline {
                                let line_height = style.size * 1.35;
                                let area = Rect::new(r.x + 20., r.y + 16., r.w - 40., r.h - 32.);
                                if let Some(draw) = paragraph {
                                    draw(s, area, value, style.size, color, line_height);
                                    return;
                                }
                                let mut line = Rect {
                                    h: line_height,
                                    ..area
                                };
                                for t in value.lines() {
                                    if line.y >= r.bottom() {
                                        break;
                                    }
                                    s.text(line, t, style.size, color, false, Align::Left);
                                    line.y += line_height;
                                }
                            } else {
                                s.text(
                                    r.inset(8.),
                                    value,
                                    style.size,
                                    color,
                                    style.bold,
                                    Align::Left,
                                );
                            }
                        }
                    }
                }
            });
        }
        scene
    }
}
