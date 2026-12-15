//! Window-specific values for apps that opt into the host's appearance.
use crate::Color;

/// System colors and text metrics for the current window. Resolve these
/// inside [App::view](crate::App::view) so appearance changes take effect
/// without restarting the app. Colors may be translucent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemStyle {
    /// Window background.
    pub window: Color,
    /// Document background.
    pub content: Color,
    /// Control background.
    pub control: Color,
    /// Standard text.
    pub text: Color,
    /// Secondary text.
    pub secondary: Color,
    /// Divider between adjacent rows.
    pub separator: Color,
    /// User's accent color.
    pub accent: Color,
    /// Fill of a selected row.
    pub selection: Color,
    /// Text over a selection.
    pub selected_text: Color,
    /// System blue.
    pub blue: Color,
    /// System green.
    pub green: Color,
    /// System orange.
    pub orange: Color,
    /// System purple.
    pub purple: Color,
    /// System red.
    pub red: Color,
    /// System yellow.
    pub yellow: Color,
    /// Keyboard focus ring.
    pub focus: Color,
    /// Body font size in points.
    pub body: f32,
    /// Caption font size in points.
    pub caption: f32,
    /// Dark appearance.
    pub dark: bool,
    /// Use higher contrast for custom elements.
    pub increase_contrast: bool,
    /// Prefer solid surfaces.
    pub reduce_transparency: bool,
}

use crate::{
    Align, ButtonStyle, Control, ControlState, Element, MenuEntry, Rect, Role, Scene, Ui, layout,
    scene::TextOverflow,
};
use std::collections::HashMap;

/// A system bezel tint. The OS resolves it when drawing the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// Standard button.
    Standard,
    /// Secondary function.
    Gray,
    /// Orange highlight.
    Orange,
    /// User's accent color.
    Accent,
}

/// How to present a [Ui::system_button]. Each button still needs an
/// accessible label and the same action it would use on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonFace {
    /// Standard push button.
    Push,
    /// Use the accent color to distinguish the primary action.
    Prominent,
    /// Show a system symbol. The label doubles as a tooltip.
    Symbol(&'static str),
    /// Fill a variable-height slot and use tabular digits.
    Flexible(f32, Tint),
}

/// Explicit presentation for a control that already has an ID and an action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Widget {
    /// System button.
    Button(ButtonFace),
    /// Trailing switch. The canvas draws its row label.
    Switch,
    /// Segment in a single-selection group identified by its first member.
    Segment(u32),
    /// Persistent search field.
    Search,
}

/// A floating surface behind the controls or a non-interactive image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decoration {
    /// Floating control background.
    Glass,
    /// A system symbol and whether it uses the accent tint.
    Symbol(&'static str, bool),
}

/// A menu entry that refers to an existing control's label, enabled state
/// and action. Only available within the supplied bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextItem {
    /// Stable owner of the action, or zero for a window command.
    pub owner: u32,
    /// Point-space area that accepts a context click.
    pub bounds: Rect,
    /// ID of the existing control.
    pub target: u32,
    /// Optional system image.
    pub symbol: Option<&'static str>,
}

// An offscreen segment still determines the width, index and selection
// of its visible siblings. Keep its label for layout without adding a
// focus stop, pointer target or action to the runtime.
enum Source {
    Visible(usize),
    HiddenSegment(Box<Element>),
}

struct Slot {
    widget: Widget,
    frame: Rect,
    source: Source,
}

/// Native presentation requests for this layout. Use
/// [Runtime::system_widgets](crate::Runtime::system_widgets) for drawing
/// and [Runtime::elements](crate::Runtime::elements) for visible targets.
#[derive(Default)]
pub struct SystemControls {
    slots: Vec<Slot>,
    // Decorations and hidden segment cells have a clip but no input target.
    placements: HashMap<u32, (Rect, Option<Widget>)>,
    pub(crate) decorations: Vec<(u32, Rect, Decoration)>,
    pub(crate) menu: Vec<ContextItem>,
    // The insertion point of each button reference among standalone rows.
    pub(crate) menu_offsets: Vec<usize>,
    pub(crate) menu_entries: Vec<MenuEntry>,
}

impl SystemControls {
    /// Presentation for a visible control. A missing ID stays on the canvas.
    pub fn widget(&self, id: u32) -> Option<Widget> {
        self.placements.get(&id)?.1
    }

    /// The enclosing viewport in window points, including nested clips.
    /// Size a native view from its original frame and clip it to this area.
    pub fn clip(&self, id: u32) -> Option<Rect> {
        self.placements.get(&id).map(|p| p.0)
    }

    pub(crate) fn widgets<'a>(
        &'a self,
        elements: &'a [Element],
    ) -> impl Iterator<Item = (&'a Element, Widget, Rect)> {
        self.slots.iter().map(|slot| {
            let element = match &slot.source {
                Source::Visible(index) => &elements[*index],
                Source::HiddenSegment(element) => element.as_ref(),
            };
            (element, slot.widget, slot.frame)
        })
    }

    /// Decorative views in paint order, with their full layout frames.
    pub fn decorations(&self) -> &[(u32, Rect, Decoration)] {
        &self.decorations
    }

    /// Commands referring to existing buttons via [Ui::context_item_for].
    pub fn menu(&self) -> &[ContextItem] {
        &self.menu
    }

    /// Rows from [Ui::context_menu] in declaration order, including submenus.
    /// Available in portable layouts for inspection and headless activation.
    pub fn menu_entries(&self) -> &[MenuEntry] {
        &self.menu_entries
    }
}

const SWITCH_WIDTH: f32 = 54.;

pub(crate) fn switch_label(scene: &mut Scene, state: ControlState<'_>, size: f32, text: Color) {
    let r = state.rect;
    let label = Rect::new(r.x, r.y, (r.w - SWITCH_WIDTH - 10.).max(0.), r.h);
    scene.text_with_overflow(
        label,
        &state.element.label,
        size,
        text,
        false,
        Align::Left,
        TextOverflow::Ellipsis,
    );
}

impl<A> Ui<A> {
    fn hosted(&self, rect: Rect) -> bool {
        self.system.is_some() && self.clip.intersection(rect).is_some()
    }

    // Called immediately after the corresponding visible element is laid out.
    fn mount(&mut self, id: u32, frame: Rect, widget: Widget) {
        debug_assert_eq!(self.elements.last().map(|e| e.id), Some(id));
        self.controls
            .placements
            .insert(id, (self.clip, Some(widget)));
        self.controls.slots.push(Slot {
            widget,
            frame,
            source: Source::Visible(self.elements.len() - 1),
        });
    }

    fn style(&self) -> ButtonStyle {
        if let Some(s) = self.system {
            ButtonStyle {
                fill: s.control,
                text: s.text,
                focus: s.focus,
                size: s.body,
                bold: false,
                ..ButtonStyle::default()
            }
        } else {
            ButtonStyle::default()
        }
    }

    /// Request a native button. A portable view draws a
    /// labeled button with the same ID and action.
    pub fn system_button(&mut self, id: u32, rect: Rect, button: Control<A>, face: ButtonFace) {
        assert_eq!(button.role, Role::Button, "expected Control::button");
        self.stock_control(id, rect, button, self.style());
        if self.hosted(rect) {
            self.mount(id, rect, Widget::Button(face));
        }
    }

    /// Lay out a label and an independently drawn system switch on one row.
    /// A click on the label and activation of the switch share one target.
    pub fn system_switch(
        &mut self,
        id: u32,
        rect: Rect,
        label: impl Into<String>,
        checked: bool,
        action: A,
    ) {
        self.system_switch_control(id, rect, Control::toggle(label, checked, action));
    }

    /// A [Control::toggle] that can be disabled with [Control::enabled].
    /// The label and switch share the same enabled state and action.
    pub fn system_switch_control(&mut self, id: u32, rect: Rect, control: Control<A>) {
        assert!(
            matches!(control.role, Role::Toggle { .. }),
            "expected Control::toggle"
        );
        self.stock_control(id, rect, control, self.style());
        if self.hosted(rect) {
            self.mount(id, rect, Widget::Switch);
        }
    }

    /// Show a single selection as equally sized segments. Each entry is
    /// (ID, label, action). Pass `None` when no preset matches a custom value.
    pub fn segmented<const N: usize>(
        &mut self,
        rect: Rect,
        choices: [(u32, &str, A); N],
        selected: Option<u32>,
    ) {
        self.segmented_controls(
            rect,
            choices.map(|(id, label, action)| {
                (id, Control::choice(label, selected == Some(id), action))
            }),
        );
    }

    /// Lay out a group of [Control::choice] items with at most one selection.
    /// Use [Control::enabled] on individual options. A disabled selection stays
    /// visible. Tab focuses the selected enabled option or the first enabled one
    /// in a hosted group. Canvas choices remain individual Tab stops.
    pub fn segmented_controls<const N: usize>(
        &mut self,
        rect: Rect,
        choices: [(u32, Control<A>); N],
    ) {
        let Some(&(group, _)) = choices.first() else {
            return;
        };
        let cells = layout::row(rect, 0., [layout::Track::Weight(1.); N]);
        let native = self.hosted(rect) && cells.iter().all(|r| r.w > 0.);
        let mut has_selection = false;
        for ((id, choice), cell) in choices.into_iter().zip(cells) {
            let Role::Choice { selected } = choice.role else {
                panic!("expected Control::choice");
            };
            assert!(
                !selected || !has_selection,
                "expected at most one selected segment"
            );
            has_selection |= selected;
            if native && cell.intersection(self.clip).is_none() {
                // Keep a uniform cell width across horizontal scrolling. The
                // action goes away but the native group keeps every index.
                self.reserve_noninteractive(id);
                self.controls.placements.insert(id, (self.clip, None));
                self.controls.slots.push(Slot {
                    widget: Widget::Segment(group),
                    frame: cell,
                    source: Source::HiddenSegment(Box::new(Element {
                        id,
                        role: choice.role,
                        bounds: Rect::default(),
                        label: choice.label,
                        enabled: false,
                    })),
                });
                continue;
            }
            self.stock_control(id, cell, choice, self.style());
            if native {
                self.mount(id, cell, Widget::Segment(group));
            }
        }
    }

    pub(crate) fn enabled_segments(&self, group: u32) -> impl DoubleEndedIterator<Item = &Element> {
        self.elements.iter().filter(move |el| {
            el.enabled && self.controls.widget(el.id) == Some(Widget::Segment(group))
        })
    }

    pub(crate) fn segment_focus(&self, group: u32) -> Option<u32> {
        // Prefer a selected member, keeping the first enabled one as fallback.
        self.enabled_segments(group)
            .min_by_key(|el| !matches!(el.role, Role::Choice { selected: true }))
            .map(|el| el.id)
    }

    /// Keep a system search field mounted even while it lacks keyboard focus.
    /// Scrolling clips the field without resizing its editor.
    pub fn search(&mut self, id: u32, rect: Rect, value: &str, placeholder: &str) {
        if self.hosted(rect) {
            self.field_styled(id, rect, value, placeholder, self.style());
            self.mount(id, rect, Widget::Search);
        } else {
            self.field(id, rect, value, placeholder);
        }
    }

    /// Place a noninteractive system view behind the native controls in
    /// this area. Reserve an ID distinct from every other element.
    /// Returns false when the app should draw its own fallback.
    pub fn decorate(&mut self, id: u32, rect: Rect, decoration: Decoration) -> bool {
        if !self.hosted(rect)
            || (decoration == Decoration::Glass
                && self.system.is_some_and(|s| s.reduce_transparency))
        {
            return false;
        }
        self.reserve_noninteractive(id);
        self.controls.placements.insert(id, (self.clip, None));
        self.controls.decorations.push((id, rect, decoration));
        true
    }

    /// Offer a visible button in the context menu over this region.
    /// A missing button has no menu entry.
    pub fn context_item(&mut self, bounds: Rect, target: u32, symbol: Option<&'static str>) {
        self.context_item_for(0, bounds, target, symbol);
    }

    /// Bind a menu command to a specific row or document. If the selection
    /// changes while the menu is open, the old item cannot act on its replacement.
    pub fn context_item_for(
        &mut self,
        owner: u32,
        bounds: Rect,
        target: u32,
        symbol: Option<&'static str>,
    ) {
        if self.system.is_some()
            && let Some(bounds) = self.clip.intersection(bounds)
        {
            self.controls
                .menu_offsets
                .push(self.controls.menu_entries.len());
            self.controls.menu.push(ContextItem {
                owner,
                bounds,
                target,
                symbol,
            });
        }
    }
}
