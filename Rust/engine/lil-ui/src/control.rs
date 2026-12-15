use crate::{Color, Element, Rect, Role, input::State};

/// What a custom control does and how assistive technology describes it.
/// Supply its appearance separately in [Ui::custom](crate::Ui::custom).
pub struct Control<A> {
    pub(crate) label: String,
    pub(crate) role: Role,
    pub(crate) action: A,
    pub(crate) enabled: bool,
}

impl<A> Control<A> {
    /// A button. Use a short action name even if you only draw an icon.
    pub fn button(label: impl Into<String>, action: A) -> Self {
        Self {
            label: label.into(),
            role: Role::Button,
            action,
            enabled: true,
        }
    }

    /// A switch. Pass the current value and an action that changes it.
    pub fn toggle(label: impl Into<String>, checked: bool, action: A) -> Self {
        Self {
            role: Role::Toggle { checked },
            ..Self::button(label, action)
        }
    }

    /// One option in a single-selection group. The app owns the selection.
    pub fn choice(label: impl Into<String>, selected: bool, action: A) -> Self {
        Self {
            role: Role::Choice { selected },
            ..Self::button(label, action)
        }
    }

    /// A disabled control stays visible, blocks clicks and skips keyboard focus.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// The state passed to a custom painter on each draw. A pointer can leave
/// and re-enter a pressed control without rebuilding the app's view.
#[derive(Clone, Copy, Debug)]
pub struct ControlState<'a> {
    /// Original rectangle in window points. Drawing is clipped to the visible
    /// portion in [Element::bounds], so scrolling keeps the content aligned.
    pub rect: Rect,
    /// Accessible name, role, current value, ID, visible bounds and enabled flag.
    pub element: &'a Element,
    /// Instantaneous hover, press and focus flags.
    pub input: State,
    /// Animated shading. Hover moves toward 0.09, press toward −0.16 and rest
    /// toward zero. Reduce Motion applies each change immediately.
    pub highlight: f32,
}

impl ControlState<'_> {
    /// Apply the same hover, press and disabled shading as the built-in buttons.
    /// Draw a focus indicator separately when `input.focused` is true.
    pub fn background(self, fill: Color) -> Color {
        let shade = if self.highlight > 0. { 0xffffff } else { 0 };
        let tint = Color::rgb(shade).opacity(fill.a);
        let fill = fill.mix(tint, self.highlight.abs());
        if self.element.enabled {
            fill
        } else {
            fill.opacity(0.44)
        }
    }
}
