use crate::{Align, Color, Control, ControlState, Rect, Scene, scene::TextOverflow};
use lil_input::{Buttons, Target};
use lil_motion::Animations;
use std::collections::HashMap;

/// Paint a paragraph using the host's text layout. The arguments are the
/// scene, content bounds, text, font size, ink and line height. All distances
/// are in points. The painter can borrow a cache for the duration of a draw.
pub type PaintParagraph<'a> = dyn FnMut(&mut Scene, Rect, &str, f32, Color, f32) + 'a;

/// Text handling for [crate::Runtime::draw_with]. The default draws all
/// text into the scene and breaks lines at explicit newlines.
#[derive(Default)]
pub struct DrawOptions<'a> {
    /// Leave the contents of [crate::Runtime::native_editors] to native
    /// widgets. The engine still draws their backgrounds.
    pub native_editors: bool,
    /// Optional word wrapping for multiline text drawn into the scene.
    pub paragraph: Option<&'a mut PaintParagraph<'a>>,
}
type PaintControl = dyn Fn(&mut Scene, ControlState<'_>) + Send + Sync;

/// A semantic description shared by native accessibility and headless inspection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Read-only text in the accessibility tree.
    Label,
    /// A control that runs an action when activated.
    Button,
    /// A switch with two states.
    Toggle {
        /// True when the switch is on.
        checked: bool,
    },
    /// One option in a group that allows a single selection.
    Choice {
        /// True when this option is the group's current selection.
        selected: bool,
    },
    /// A single line of editable text.
    Field,
    /// A multiline plain-text document.
    Editor,
}

/// A visible label or control in the current view.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Nonzero ID that identifies the same element across view rebuilds.
    pub id: u32,
    /// The element's purpose and any checked or selected state.
    pub role: Role,
    /// The visible rectangle in window points after all enclosing clips.
    pub bounds: Rect,
    /// Display text for labels and buttons, or the accessible name of an editor.
    pub label: String,
    /// Disabled controls remain visible and skip focus and activation.
    pub enabled: bool,
}

/// Colors and dimensions for buttons, choices, toggles and fields.
#[derive(Clone, Copy, Debug)]
pub struct ButtonStyle {
    /// Background color before hover and press effects.
    pub fill: Color,
    /// Foreground color for the label or field text.
    pub text: Color,
    /// Color of the focus outline and the track of a checked switch.
    pub focus: Color,
    /// Corner radius in points. Zero gives square corners.
    pub radius: f32,
    /// Font size in points.
    pub size: f32,
    /// Draw the text in bold.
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

/// The current contents and placement of an editor. This includes user text.
/// Use [crate::Runtime::elements] for an inspection that omits editor contents.
pub struct Editor {
    /// Stable ID for [crate::Event::Edit] and [crate::Event::Submit].
    pub id: u32,
    /// Visible bounds in window points after clipping.
    pub bounds: Rect,
    /// The app's committed value. Do not overwrite uncommitted input.
    pub text: String,
    /// Prompt for an empty editor and its accessible name.
    pub placeholder: String,
    /// In a system window, the single-line editor uses the same foreground
    /// and typography as the canvas. The canvas still draws the background.
    pub field_style: Option<ButtonStyle>,
    pub(crate) multiline: bool,
    /// A document revision change signals an external edit. Ordinary
    /// keystrokes preserve this value. Single-line fields use zero.
    pub revision: u64,
}

/// Editors whose contents the host draws when [DrawOptions::native_editors]
/// is enabled. A document can remain mounted while a field has focus.
#[derive(Clone, Copy)]
pub struct NativeEditors<'a> {
    /// The focused single-line field, if any.
    pub field: Option<&'a Editor>,
    /// The focused multiline editor or the first visible document.
    pub document: Option<&'a Editor>,
}

// Store geometry separately from the per-frame interaction styles. Only the latter
// change when a pointer moves from one button to another.
enum Paint {
    Quad(Color, f32, f32, Color),
    Text(String, f32, Color, bool, Align, TextOverflow),
    Label(usize, f32, Color, bool, Align, TextOverflow),
    Monospace(String, f32, Color, Align),
    MonospaceLabel(usize, f32, Color, Align),
    Control(usize, ButtonStyle),
    Custom(usize, Box<PaintControl>),
    Icon(crate::Icon, Color),
    Symbol(crate::Symbol, Color),
}

struct Item {
    rect: Rect,
    clip: Rect,
    paint: Paint,
}

// Every visible ID has one binding. Keep editors in declaration order for
// focus and use the binding to locate each one when painting a form.
enum Binding<A> {
    Label,
    Action(A),
    Menu { index: usize, action: A },
    Editor(usize),
}

/// Builds the current view in window points, measured from the top left.
/// Pass `&mut Ui` and a rectangle to a function to draw a component.
/// Later controls take precedence where controls overlap. Tab follows
/// declaration order and skips disabled controls.
///
/// Keep each label and control ID stable across rebuilds. Adding a visible
/// element with ID zero or an ID already in the view panics.
pub struct Ui<A> {
    pub(crate) system: Option<crate::SystemStyle>,
    bounds: Rect,
    pub(crate) clip: Rect,
    pub(crate) controls: crate::SystemControls,
    bindings: HashMap<u32, Binding<A>>,
    items: Vec<Item>,
    pub(crate) elements: Vec<Element>,
    pub(crate) targets: Vec<Target>,
    pub(crate) editors: Vec<Editor>,
}

impl<A> Ui<A> {
    pub(crate) fn new(bounds: Rect) -> Self {
        Self {
            system: None,
            controls: crate::SystemControls::default(),
            bounds,
            clip: bounds,
            bindings: HashMap::new(),
            items: vec![],
            elements: vec![],
            targets: vec![],
            editors: vec![],
        }
    }

    /// Window appearance supplied by the host. [Window::system_style](crate::Window::system_style)
    /// opts a window in. Headless and portable layouts start with no system style.
    pub fn system_style(&self) -> Option<crate::SystemStyle> {
        self.system
    }

    /// Full window bounds in points, unchanged inside [Self::with_clip].
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    pub(crate) fn has_target(&self, id: u32) -> bool {
        matches!(
            self.bindings.get(&id),
            Some(Binding::Action(_) | Binding::Editor(_))
        )
    }

    pub(crate) fn action_for(&self, id: u32) -> Option<&A> {
        match self.bindings.get(&id)? {
            Binding::Action(action) => Some(action),
            _ => None,
        }
    }

    pub(crate) fn bind_menu(&mut self, id: u32, action: A, index: usize) {
        let binding = Binding::Menu { index, action };
        assert!(
            id != 0 && self.bindings.insert(id, binding).is_none(),
            "expected a unique, nonzero menu command id, got {id}"
        );
    }

    pub(crate) fn menu_action(&self, id: u32) -> Option<(&crate::MenuEntry, &A)> {
        match self.bindings.get(&id)? {
            Binding::Menu { index, action } => Some((&self.controls.menu_entries[*index], action)),
            _ => None,
        }
    }

    /// Limit drawing and hit testing to the intersection with the current clip.
    /// Coordinates stay relative to the window. An empty intersection skips `draw`.
    pub fn with_clip(&mut self, bounds: Rect, draw: impl FnOnce(&mut Self)) {
        let previous = self.clip;
        if let Some(clip) = previous.intersection(bounds) {
            self.clip = clip;
            draw(self);
            self.clip = previous;
        }
    }

    /// Fill a rectangle with a corner radius in points. Use zero for sharp corners.
    pub fn fill(&mut self, rect: Rect, color: Color, radius: f32) {
        self.quad(rect, color, radius, 0., Color::TRANSPARENT);
    }

    /// Draw a filled rectangle with a border in `stroke`. Corner radius and
    /// border width are in points, each capped at half the shorter side.
    pub fn quad(&mut self, rect: Rect, fill: Color, radius: f32, border: f32, stroke: Color) {
        self.push(rect, Paint::Quad(fill, radius, border, stroke));
    }

    /// Center a decorative icon in the largest square that fits inside `bounds`.
    pub fn icon(&mut self, icon: crate::Icon, bounds: Rect, color: Color) {
        self.push(bounds, Paint::Icon(icon, color));
    }

    /// Draw a decorative system symbol on the canvas, respecting clipping
    /// and paint order. Keep its accessible name on the enclosing control.
    pub fn symbol(&mut self, symbol: crate::Symbol, bounds: Rect, color: Color) {
        self.push(bounds, Paint::Symbol(symbol, color));
    }

    /// Draw decorative text at the given point size, clipping overflow.
    /// Use [Self::label] for values a screen reader should announce.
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

    /// Draw one decorative line in the system monospaced font, clipping overflow.
    /// Use [Self::monospace_label] for text a screen reader should announce.
    pub fn monospace(
        &mut self,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) {
        self.push(rect, Paint::Monospace(text.into(), size, color, align));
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

    /// Draw text at the given point size and expose the full string to
    /// accessibility and inspection. A label never receives focus.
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
        if let Some(index) = self.element(id, rect, text.into(), Role::Label, true, Binding::Label)
        {
            self.push(
                rect,
                Paint::Label(index, size, color, bold, align, TextOverflow::Clip),
            );
        }
    }

    /// Draw one monospaced line and expose the full text to accessibility
    /// and inspection, even when the line is clipped.
    pub fn monospace_label(
        &mut self,
        id: u32,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) {
        if let Some(index) = self.element(id, rect, text.into(), Role::Label, true, Binding::Label)
        {
            self.push(rect, Paint::MonospaceLabel(index, size, color, align));
        }
    }

    /// Fit a label with an ellipsis when necessary. Assistive technology
    /// and [crate::Runtime::inspect] still receive the full string.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipsized_label(
        &mut self,
        id: u32,
        rect: Rect,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
        align: Align,
    ) {
        if let Some(index) = self.element(id, rect, text.into(), Role::Label, true, Binding::Label)
        {
            self.push(
                rect,
                Paint::Label(index, size, color, bold, align, TextOverflow::Ellipsis),
            );
        }
    }

    /// Draw an enabled button that sends `action` on activation.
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

    /// Draw a button that can be disabled. A disabled button appears dimmed,
    /// blocks clicks on controls beneath it and cannot receive focus.
    pub fn button_enabled(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        action: A,
        style: ButtonStyle,
        enabled: bool,
    ) {
        self.stock_control(
            id,
            rect,
            Control::button(label, action).enabled(enabled),
            style,
        );
    }

    /// Draw a switch using the model's `checked` value. The action handler
    /// updates that value when the user activates the switch.
    pub fn toggle(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        checked: bool,
        action: A,
        style: ButtonStyle,
    ) {
        self.stock_control(id, rect, Control::toggle(label, checked, action), style);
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
        style: ButtonStyle,
    ) {
        self.stock_control(id, rect, Control::choice(label, selected, action), style);
    }

    pub(crate) fn stock_control(
        &mut self,
        id: u32,
        rect: Rect,
        control: Control<A>,
        mut style: ButtonStyle,
    ) {
        if matches!(control.role, Role::Choice { selected: true }) {
            std::mem::swap(&mut style.fill, &mut style.text);
        }
        self.control(id, rect, control, |index| Paint::Control(index, style));
    }

    /// Draw your own button, switch or choice with built-in keyboard, pointer
    /// and accessibility handling. The painter runs on each draw while the
    /// control is visible. Capture owned values with `move`. No stock visuals
    /// are drawn, so include a visible focus indicator.
    ///
    /// ```
    /// use lil_ui::{Color, Control, Icon, Ui};
    ///
    /// fn pin(ui: &mut Ui<()>, pinned: bool) {
    ///     let toggle = Control::toggle("Pin", pinned, ());
    ///     ui.custom(1, ui.bounds(), toggle, move |scene, state| {
    ///         let ink = Color::rgb(if pinned { 0xffcb44 } else { 0xe2e4e9 });
    ///         let fill = state.background(Color::rgb(0x22262e));
    ///         let border = if state.input.focused { 2. } else { 0. };
    ///         scene.quad(state.rect, fill, 8., border, ink);
    ///         scene.icon(Icon::Star, state.rect.inset(6.), ink);
    ///     });
    /// }
    /// ```
    pub fn custom(
        &mut self,
        id: u32,
        rect: Rect,
        control: Control<A>,
        paint: impl Fn(&mut Scene, ControlState<'_>) + Send + Sync + 'static,
    ) {
        self.control(id, rect, control, |index| {
            Paint::Custom(index, Box::new(paint))
        });
    }

    fn control(
        &mut self,
        id: u32,
        rect: Rect,
        control: Control<A>,
        paint: impl FnOnce(usize) -> Paint,
    ) {
        if let Some(index) = self.element(
            id,
            rect,
            control.label,
            control.role,
            control.enabled,
            Binding::Action(control.action),
        ) {
            self.push(rect, paint(index));
        }
    }

    /// Draw a single-line field using the window's appearance. Store the text from
    /// [crate::Event::Edit] in the model and pass it back as `value`.
    /// The placeholder is also the field's accessible name.
    pub fn field(
        &mut self,
        id: u32,
        rect: Rect,
        value: impl Into<String>,
        placeholder: impl Into<String>,
    ) {
        let Some(s) = self.system else {
            return self.field_styled(id, rect, value, placeholder, ButtonStyle::default());
        };
        let style = ButtonStyle {
            fill: s.content,
            text: s.text,
            focus: s.focus,
            size: s.body,
            ..ButtonStyle::default()
        };
        self.field_styled(id, rect, value, placeholder, style);
        let edge = if s.increase_contrast {
            s.secondary
        } else {
            s.separator
        };
        self.quad(rect, Color::TRANSPARENT, style.radius, 1., edge);
    }

    /// Draw a [field](Self::field) with a custom style. The native editor
    /// draws the focused text on macOS.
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
                field_style: self.system.map(|_| style),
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
        // Only one document owns the native text view. Keep the other
        // documents in the same appearance when focus moves between them.
        let mut style = ButtonStyle {
            fill: Color::rgb(0x17181f),
            radius: 0.,
            size: 16.,
            ..ButtonStyle::default()
        };
        if let Some(s) = self.system {
            style.fill = s.content;
            style.text = s.text;
            style.focus = s.focus;
            style.size = s.body;
        }
        self.edit(
            Editor {
                id,
                bounds: rect,
                text: value.into(),
                placeholder: placeholder.into(),
                field_style: None,
                multiline: true,
                revision,
            },
            style,
        );
    }

    fn edit(&mut self, mut editor: Editor, style: ButtonStyle) {
        let rect = editor.bounds;
        let role = if editor.multiline {
            Role::Editor
        } else {
            Role::Field
        };
        let binding = Binding::Editor(self.editors.len());
        if let Some(index) = self.element(
            editor.id,
            rect,
            editor.placeholder.clone(),
            role,
            true,
            binding,
        ) {
            editor.bounds = self.elements[index].bounds;
            self.editors.push(editor);
            self.push(rect, Paint::Control(index, style));
        }
    }

    pub(crate) fn reserve_decoration(&mut self, id: u32) {
        assert!(
            id != 0 && self.bindings.insert(id, Binding::Label).is_none(),
            "expected a unique, nonzero decoration id, got {id}"
        );
    }

    fn element(
        &mut self,
        id: u32,
        rect: Rect,
        label: String,
        role: Role,
        enabled: bool,
        binding: Binding<A>,
    ) -> Option<usize> {
        let bounds = rect.intersection(self.clip)?;
        assert!(
            id != 0 && self.bindings.insert(id, binding).is_none(),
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
        match self.bindings.get(&id)? {
            Binding::Editor(i) => Some(&self.editors[*i]),
            _ => None,
        }
    }

    // The native host has one scrollable text view. Leave it attached when a
    // toolbar action takes focus so AppKit retains its insertion point and undo.
    pub(crate) fn native_editors(&self, focused: Option<u32>) -> NativeEditors<'_> {
        let active = focused.and_then(|id| self.editor_for(id));
        NativeEditors {
            field: active.filter(|e| !e.multiline),
            document: active
                .filter(|e| e.multiline)
                .or_else(|| self.editors.iter().find(|e| e.multiline)),
        }
    }

    pub(crate) fn paint(
        &self,
        buttons: &Buttons,
        motion: &Animations<u32>,
        hosted: bool,
        mut options: DrawOptions<'_>,
    ) -> Scene {
        let mut scene = Scene::new(self.bounds);
        let mounted = self
            .native_editors(buttons.focused())
            .document
            .map(|e| e.id);
        let state = |index: usize, rect| {
            let element = &self.elements[index];
            ControlState {
                rect,
                element,
                input: buttons.state(element.id),
                highlight: motion.value(&element.id),
            }
        };
        for item in &self.items {
            let r = item.rect;
            scene.with_clip(item.clip, |s| match &item.paint {
                Paint::Quad(c, radius, border, stroke) => s.quad(r, *c, *radius, *border, *stroke),
                Paint::Text(t, size, c, bold, align, overflow) => {
                    s.text_with_overflow(r, t, *size, *c, *bold, *align, *overflow)
                }
                Paint::Label(index, size, c, bold, align, overflow) => s.text_with_overflow(
                    r,
                    &self.elements[*index].label,
                    *size,
                    *c,
                    *bold,
                    *align,
                    *overflow,
                ),
                Paint::Monospace(t, size, c, align) => s.monospace(r, t, *size, *c, *align),
                Paint::MonospaceLabel(index, size, c, align) => {
                    s.monospace(r, &self.elements[*index].label, *size, *c, *align)
                }
                Paint::Icon(icon, c) => s.icon(*icon, r, *c),
                Paint::Symbol(symbol, c) => s.symbol(symbol.clone(), r, *c),
                Paint::Custom(index, draw) => draw(s, state(*index, r)),
                Paint::Control(index, style) => {
                    let control = state(*index, r);
                    let el = control.element;
                    let alpha = if el.enabled { 1. } else { 0.44 };
                    let text = style.text.opacity(alpha);
                    if hosted && let Some(widget) = self.controls.widget(el.id) {
                        if widget == crate::Widget::Switch {
                            // A regular AppKit switch can be 54 points wide.
                            let label = Rect::new(r.x, r.y, (r.w - 64.).max(0.), r.h);
                            s.text_with_overflow(
                                label,
                                &el.label,
                                style.size,
                                text,
                                false,
                                Align::Left,
                                TextOverflow::Ellipsis,
                            );
                        }
                        return;
                    }
                    let focused = control.input.focused;
                    s.quad(
                        r,
                        control.background(style.fill),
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
                                    style.focus.opacity(alpha)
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
                            s.quad(thumb, ink.opacity(alpha), h / 2., 0., Color::TRANSPARENT);
                            let label = Rect::new(r.x + margin, r.y, r.w - 3. * margin - w, r.h);
                            s.text(label, &el.label, style.size, text, style.bold, Align::Left);
                        }
                        Role::Field | Role::Editor => {
                            let editor = self.editor_for(el.id).unwrap();
                            if options.native_editors && (focused || mounted == Some(el.id)) {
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
                                s.with_clip(area, |s| {
                                    if let Some(draw) = &mut options.paragraph {
                                        return draw(
                                            s,
                                            area,
                                            value,
                                            style.size,
                                            color,
                                            line_height,
                                        );
                                    }
                                    for (index, t) in value.lines().enumerate() {
                                        let y = index as f32 * line_height;
                                        if y + line_height > area.h {
                                            break;
                                        }
                                        let line =
                                            Rect::new(area.x, area.y + y, area.w, line_height);
                                        s.text(line, t, style.size, color, false, Align::Left);
                                    }
                                });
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
