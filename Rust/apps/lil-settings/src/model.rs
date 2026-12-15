//! Preferences last for this session. Searching and filtering never edit them.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Ocean,
    Pine,
    Plum,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Ocean, Self::Pine, Self::Plum];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ocean => "Ocean",
            Self::Pine => "Pine",
            Self::Plum => "Plum",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Contrast,
    Compact,
    Descriptions,
    Alphabetical,
}

impl Switch {
    pub fn label(self) -> &'static str {
        match self {
            Self::Contrast => "High contrast",
            Self::Compact => "Compact spacing",
            Self::Descriptions => "Show descriptions",
            Self::Alphabetical => "Alphabetical order",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Contrast => "Brighten text and strengthen borders.",
            Self::Compact => "Reduce the space between controls.",
            Self::Descriptions => "Show a short explanation under each switch.",
            Self::Alphabetical => "Sort settings by name from A to Z.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Theme,
    Switch(Switch),
}

impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => "Color theme",
            Self::Switch(s) => s.label(),
        }
    }

    fn matches(self, query: &str) -> bool {
        let detail = match self {
            Self::Theme => "Ocean Pine Plum",
            Self::Switch(s) => s.description(),
        };
        let text = format!("{} {detail}", self.label()).to_ascii_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open(Page),
    Back,
    Forward,
    Find,
    Filter,
    ClearFilter,
    ChangedOnly,
    Reset,
    Theme(Theme),
    Toggle(Switch),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Accessibility,
    Appearance,
    Layout,
    Organization,
    All,
    Changes,
    About,
}

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Accessibility => "Accessibility",
            Self::Appearance => "Appearance",
            Self::Layout => "Layout",
            Self::Organization => "Organization",
            Self::All => "All Settings",
            Self::Changes => "Changed Settings",
            Self::About => "About",
        }
    }

    pub fn includes(self, item: Item) -> bool {
        use Switch::*;
        matches!(
            (self, item),
            (Self::All | Self::Changes, _)
                | (Self::Appearance, Item::Theme)
                | (Self::Accessibility, Item::Switch(Contrast))
                | (Self::Layout, Item::Switch(Compact | Descriptions))
                | (Self::Organization, Item::Switch(Alphabetical))
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub theme: Theme,
    pub contrast: bool,
    pub compact: bool,
    pub descriptions: bool,
    pub alphabetical: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::Ocean,
            contrast: false,
            compact: false,
            descriptions: true,
            alphabetical: false,
        }
    }
}

impl Preferences {
    pub fn enabled(self, switch: Switch) -> bool {
        match switch {
            Switch::Contrast => self.contrast,
            Switch::Compact => self.compact,
            Switch::Descriptions => self.descriptions,
            Switch::Alphabetical => self.alphabetical,
        }
    }

    fn changed(self, item: Item) -> bool {
        let initial = Self::default();
        match item {
            Item::Theme => self.theme != initial.theme,
            Item::Switch(s) => self.enabled(s) != initial.enabled(s),
        }
    }
}

#[derive(Default)]
pub struct Settings {
    pub prefs: Preferences,
    pub search: String,
    pub changed_only: bool,
    pub page: Page,
    pub back: Vec<Page>,
    pub forward: Vec<Page>,
    pub focus_search: bool,
}

impl Settings {
    pub fn current(&self) -> Page {
        if self.changed_only {
            Page::Changes
        } else if !self.search.is_empty() {
            Page::All
        } else {
            self.page
        }
    }

    fn visit(&mut self, page: Page) {
        self.search.clear();
        self.changed_only = page == Page::Changes;
        self.page = if self.changed_only { Page::All } else { page };
    }

    pub fn filtered(&self) -> bool {
        self.changed_only || !self.search.is_empty()
    }

    pub fn visible(&self) -> Vec<Item> {
        use Switch::*;
        let mut rows = vec![
            Item::Theme,
            Item::Switch(Contrast),
            Item::Switch(Compact),
            Item::Switch(Descriptions),
            Item::Switch(Alphabetical),
        ];
        let query = self.search.to_ascii_lowercase();
        rows.retain(|item| {
            (!self.changed_only || self.prefs.changed(*item))
                && (query.is_empty() || item.matches(&query))
        });
        if self.prefs.alphabetical {
            rows.sort_by_key(|item| item.label());
        }
        rows
    }

    pub fn filter(&mut self, text: &str) -> Result<(), String> {
        if text.contains(['\r', '\n', '\0']) {
            return Err("Enter a single line of search text.".into());
        }
        text.clone_into(&mut self.search);
        Ok(())
    }

    pub fn apply(&mut self, command: Command) -> Result<(), String> {
        use Command::*;
        let prefs = &mut self.prefs;
        match command {
            Find => self.focus_search = true,
            Open(page) => {
                let previous = self.current();
                if previous != page {
                    self.back.push(previous);
                    self.forward.clear();
                }
                self.visit(page);
            }
            Back => {
                let page = self.back.pop().ok_or("No previous page.")?;
                self.forward.push(self.current());
                self.visit(page);
            }
            Forward => {
                let page = self.forward.pop().ok_or("No next page.")?;
                self.back.push(self.current());
                self.visit(page);
            }
            Filter => return Err("Supply search text with filter.".into()),
            ClearFilter => {
                self.search.clear();
                self.changed_only = false;
            }
            ChangedOnly => self.changed_only = !self.changed_only,
            Theme(choice) => prefs.theme = choice,
            Toggle(switch) => {
                let current = match switch {
                    Switch::Contrast => &mut prefs.contrast,
                    Switch::Compact => &mut prefs.compact,
                    Switch::Descriptions => &mut prefs.descriptions,
                    Switch::Alphabetical => &mut prefs.alphabetical,
                };
                *current = !*current;
            }
            Reset => {
                if *prefs == Preferences::default() {
                    return Err("All settings already use their defaults.".into());
                }
                *prefs = Preferences::default();
                self.changed_only = false;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_and_sort_preserve_the_values_of_filtered_settings() {
        let mut model = Settings::default();
        model.filter("  SpAcE Compact ").unwrap();
        assert_eq!(model.visible(), [Item::Switch(Switch::Compact)]);
        model.apply(Command::Toggle(Switch::Compact)).unwrap();
        model.apply(Command::ClearFilter).unwrap();
        model.apply(Command::Toggle(Switch::Alphabetical)).unwrap();
        let labels: Vec<_> = model.visible().iter().map(|item| item.label()).collect();
        assert!(labels.is_sorted());
        assert!(model.prefs.compact);
    }

    #[test]
    fn changed_only_intersects_search_and_reacts_to_undoing_a_change() {
        let mut model = Settings::default();
        model.apply(Command::ChangedOnly).unwrap();
        assert!(model.visible().is_empty());
        model.apply(Command::Theme(Theme::Plum)).unwrap();
        model.apply(Command::Toggle(Switch::Descriptions)).unwrap();
        assert_eq!(model.visible().len(), 2);
        model.filter("plum").unwrap();
        assert_eq!(model.visible(), [Item::Theme]);
        model.apply(Command::Theme(Theme::Ocean)).unwrap();
        assert!(model.visible().is_empty());
        model.apply(Command::Reset).unwrap();
        assert_eq!(model.prefs, Preferences::default());
        assert_eq!(model.search, "plum");
        assert!(!model.changed_only);
        assert!(model.apply(Command::Reset).is_err());
    }
}
