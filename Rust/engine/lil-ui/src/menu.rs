use crate::{Rect, Ui};

/// The purpose of a row in a context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRole {
    /// A command with no state indicator.
    Action,
    /// An independent on/off option.
    Check,
    /// A checkbox whose underlying values differ.
    Mixed,
    /// One option in a mutually exclusive group.
    Radio,
    /// A divider between sections.
    Separator,
    /// A noninteractive section title.
    Header,
    /// A row that opens a child menu.
    Submenu,
}

/// One row for a host to present. [Ui::context_menu] keeps the corresponding
/// typed action in the runtime, outside the focus and pointer target lists.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuEntry {
    /// Stable owner of the menu, or zero for a window command.
    pub owner: u32,
    /// Visible area that accepts a context click, in window points.
    pub bounds: Rect,
    /// Action ID, or zero for a separator, header or submenu.
    pub id: u32,
    /// Zero for a top-level row. Children immediately follow their parent.
    pub depth: u32,
    /// How the host should present this row.
    pub role: MenuRole,
    /// Visible title.
    pub label: String,
    /// Optional system image.
    pub symbol: Option<&'static str>,
    /// Whether this command can run or this submenu can open.
    pub enabled: bool,
    /// The checkbox is checked or the radio option is selected.
    pub selected: bool,
    /// Request the system's destructive action treatment.
    pub destructive: bool,
}

enum Content<A> {
    Command {
        id: u32,
        action: A,
        indicator: (MenuRole, bool),
    },
    Header,
    Separator,
    Submenu(Vec<MenuItem<A>>),
}

/// A typed command or structural row for [Ui::context_menu].
pub struct MenuItem<A> {
    content: Content<A>,
    label: String,
    symbol: Option<&'static str>,
    enabled: bool,
    destructive: bool,
}

impl<A> MenuItem<A> {
    fn row(label: impl Into<String>, content: Content<A>) -> Self {
        Self {
            content,
            label: label.into(),
            symbol: None,
            enabled: true,
            destructive: false,
        }
    }

    /// A command with a stable ID distinct from all other commands and controls.
    pub fn new(id: u32, label: impl Into<String>, action: A) -> Self {
        Self::row(
            label,
            Content::Command {
                id,
                action,
                indicator: (MenuRole::Action, false),
            },
        )
    }

    /// Separate adjacent groups of commands.
    pub fn separator() -> Self {
        Self::row("", Content::Separator)
    }

    /// Start a labeled section. A header cannot be activated.
    pub fn header(label: impl Into<String>) -> Self {
        Self::row(label, Content::Header)
    }

    /// Open another menu. An empty submenu is disabled.
    pub fn submenu(label: impl Into<String>, items: impl IntoIterator<Item = Self>) -> Self {
        Self::row(label, Content::Submenu(items.into_iter().collect()))
    }

    /// Disable a command or a whole branch, keeping its rows visible.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Display a system image beside the title when available.
    #[must_use]
    pub fn symbol(mut self, name: &'static str) -> Self {
        self.symbol = Some(name);
        self
    }

    /// Give a command the system's destructive action appearance.
    #[must_use]
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    fn indicator(mut self, role: MenuRole, selected: bool) -> Self {
        if let Content::Command { indicator, .. } = &mut self.content {
            *indicator = (role, selected);
        }
        self
    }

    /// Display a checkbox. The action should update the model's value.
    #[must_use]
    pub fn checked(self, checked: bool) -> Self {
        self.indicator(MenuRole::Check, checked)
    }

    /// Display a partially checked command, for example for a mixed selection.
    #[must_use]
    pub fn mixed(self) -> Self {
        self.indicator(MenuRole::Mixed, false)
    }

    /// Display one radio option. Derive the selection from a shared model value.
    #[must_use]
    pub fn radio(self, selected: bool) -> Self {
        self.indicator(MenuRole::Radio, selected)
    }
}

impl<A> Ui<A> {
    /// Offer a menu on a secondary click inside the visible portion of `bounds`.
    /// Use a stable `owner` for the row or document, or zero for window commands.
    /// Give each command a unique nonzero ID, including disabled commands.
    /// Menu commands leave keyboard focus in the view and need no visible button.
    ///
    /// ```
    /// use lil_ui::{MenuItem, Rect, Ui};
    ///
    /// enum Action { Pin, MoveTo(u32) }
    ///
    /// fn file_menu(ui: &mut Ui<Action>, file: u32, row: Rect, pinned: bool) {
    ///     ui.context_menu(file, row, [
    ///         MenuItem::new(1, "Pin", Action::Pin).checked(pinned).symbol("pin"),
    ///         MenuItem::separator(),
    ///         MenuItem::submenu("Move to", [
    ///             MenuItem::new(2, "Archive", Action::MoveTo(42)),
    ///         ]),
    ///     ]);
    /// }
    /// ```
    pub fn context_menu(
        &mut self,
        owner: u32,
        bounds: Rect,
        items: impl IntoIterator<Item = MenuItem<A>>,
    ) {
        if let Some(bounds) = self.clip.intersection(bounds) {
            for item in items {
                self.menu_row(owner, bounds, item, 0, true);
            }
        }
    }

    fn menu_row(&mut self, owner: u32, bounds: Rect, item: MenuItem<A>, depth: u32, active: bool) {
        let enabled = active && item.enabled;
        let (id, role, selected, enabled, children) = match item.content {
            Content::Command {
                id,
                action,
                indicator: (role, selected),
            } => {
                self.bind_menu(id, action, self.controls.menu_entries.len());
                (id, role, selected, enabled, vec![])
            }
            Content::Header => (0, MenuRole::Header, false, false, vec![]),
            Content::Separator => (0, MenuRole::Separator, false, false, vec![]),
            Content::Submenu(items) => (
                0,
                MenuRole::Submenu,
                false,
                enabled && !items.is_empty(),
                items,
            ),
        };
        self.controls.menu_entries.push(MenuEntry {
            owner,
            bounds,
            id,
            depth,
            role,
            label: item.label,
            symbol: item.symbol,
            enabled,
            selected,
            destructive: id != 0 && item.destructive,
        });
        for child in children {
            self.menu_row(owner, bounds, child, depth + 1, enabled);
        }
    }
}
