//! Keep sidebar identities and public command names independent of filtering.
use crate::Command;
use lil_ui::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    Buttons,
    Switches,
    Segments,
    Menus,
    Custom,
    Fields,
    Search,
    Editor,
    Symbols,
    Colors,
    Typography,
    Glass,
    Window,
}

impl Page {
    pub const ALL: [Self; 13] = [
        Self::Buttons,
        Self::Switches,
        Self::Segments,
        Self::Menus,
        Self::Custom,
        Self::Fields,
        Self::Search,
        Self::Editor,
        Self::Symbols,
        Self::Colors,
        Self::Typography,
        Self::Glass,
        Self::Window,
    ];

    pub fn id(self) -> u32 {
        10 + self as u32
    }

    pub fn group(self) -> &'static str {
        match self {
            Self::Buttons | Self::Switches | Self::Segments | Self::Menus | Self::Custom => {
                "Controls"
            }
            Self::Fields | Self::Search | Self::Editor => "Text input",
            _ => "Appearance",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Switches => "Switches",
            Self::Segments => "Segmented Control",
            Self::Menus => "Context Menus",
            Self::Custom => "Custom Controls",
            Self::Fields => "Text Fields",
            Self::Search => "Search",
            Self::Editor => "Text Editor",
            Self::Symbols => "Symbols",
            Self::Colors => "Colors",
            Self::Typography => "Typography",
            Self::Glass => "Glass",
            Self::Window => "Window",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Buttons => "cursorarrow.click",
            Self::Switches => "switch.2",
            Self::Segments => "rectangle.split.3x1",
            Self::Menus => "menubar.rectangle",
            Self::Custom => "star.circle",
            Self::Fields => "character.cursor.ibeam",
            Self::Search => "magnifyingglass",
            Self::Editor => "square.and.pencil",
            Self::Symbols => "square.grid.2x2",
            Self::Colors => "paintpalette",
            Self::Typography => "textformat",
            Self::Glass => "square.on.square",
            Self::Window => "macwindow",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Buttons => "Compare native button styles, tints and disabled states.",
            Self::Switches => "Toggle a switch by clicking its label or the switch itself.",
            Self::Segments => "Compare single selection, no selection and different group sizes.",
            Self::Menus => "Right-click a target to open its menu and try each command.",
            Self::Custom => {
                "Combine custom drawing with keyboard focus and built-in control roles."
            }
            Self::Fields => "Compare default and styled single-line text input.",
            Self::Search => "Type to filter, press Return to select and use Escape to clear.",
            Self::Editor => "Try multiline input, versioned replacements and undo.",
            Self::Symbols => "Compare system symbol weights, colors and portable fallbacks.",
            Self::Colors => "Inspect the system palette for this window’s appearance.",
            Self::Typography => "Compare alignment, font metrics and overflow behavior.",
            Self::Glass => "Compare native glass and its opaque fallback.",
            Self::Window => "Compare title bars and resize the window to see its measurements.",
        }
    }

    pub fn matches(self, query: &str) -> bool {
        self.matching_case(query).is_some()
    }

    pub fn matching_case(self, query: &str) -> Option<usize> {
        if query.trim().is_empty() {
            return Some(0);
        }
        let aliases = match self {
            Self::Buttons => "nsbutton system_button buttonface push prominent flexible tint",
            Self::Switches => "nsswitch system_switch toggle",
            Self::Segments => "nssegmentedcontrol segments choice",
            Self::Menus => {
                "nsmenu context_menu context_item_for menuitem submenu checkbox radio separator right click"
            }
            Self::Custom => "choice toggle canvas hover",
            Self::Fields => "nstextfield field_styled input single line",
            Self::Search => "nssearchfield find filter",
            Self::Editor => "nstextview editor_versioned multiline document",
            Self::Symbols => {
                "sf symbols symbolweight icon glyph fallback decorate decoration::symbol"
            }
            Self::Colors => "nscolor system_style colour accent palette",
            Self::Typography => "nsfont fonts monospace_label ellipsized_label caption alignment",
            Self::Glass => {
                "nsglasseffectview decorate decoration::glass liquid material transparency"
            }
            Self::Window => "nswindow title bar unified_titlebar system style contrast motion size",
        };
        let terms = format!("{} {} {aliases}", self.group(), self.name()).to_lowercase();
        let query = query.to_lowercase();
        let words = query.split_whitespace().map(|word| {
            word.strip_prefix("ui.")
                .or_else(|| word.strip_prefix("ui::"))
                .unwrap_or(word)
                .trim_end_matches("()")
        });
        let cases = crate::pages::cases(self);
        if let Some(i) = cases
            .iter()
            .position(|case| case.title.eq_ignore_ascii_case(query.trim()))
        {
            return Some(i);
        }
        if words.clone().all(|word| terms.contains(word)) {
            return Some(0);
        }
        if query.starts_with("ui.") || query.starts_with("ui::") {
            return None;
        }
        cases.iter().position(|case| {
            let title = case.title.to_lowercase();
            words
                .clone()
                .all(|word| terms.contains(word) || title.contains(word))
        })
    }

    pub fn initial(self) -> usize {
        match self {
            Self::Symbols => 3, // Regular
            Self::Window => 1,  // This window uses a unified title bar.
            _ => 0,
        }
    }

    pub fn maximum(self) -> Option<usize> {
        Some(match self {
            Self::Buttons => 3,
            Self::Switches => 7,
            Self::Segments | Self::Glass | Self::Typography => 2,
            Self::Menus | Self::Search => 3,
            Self::Custom => 5,
            Self::Symbols => 8,
            Self::Colors => 15,
            Self::Window => 1,
            Self::Editor | Self::Fields => return None,
        })
    }

    pub const fn action(self) -> Action<Command> {
        let (id, help) = match self {
            Self::Buttons => ("buttons", "Compare native button styles."),
            Self::Switches => ("switches", "Compare switch states."),
            Self::Segments => ("segments", "Try segmented control options."),
            Self::Menus => ("menus", "Compare native context menus."),
            Self::Custom => ("custom", "Try custom drawing and control roles."),
            Self::Fields => ("fields", "Edit single-line text fields."),
            Self::Search => ("search", "Filter a list with a search field."),
            Self::Editor => ("editor", "Edit multiline text."),
            Self::Symbols => ("symbols", "Browse system symbols and portable fallbacks."),
            Self::Colors => ("colors", "Inspect semantic system colors."),
            Self::Typography => ("typography", "Compare text styles and alignment."),
            Self::Glass => ("glass", "Compare glass and solid backgrounds."),
            Self::Window => ("window", "Preview window styles and measurements."),
        };
        Action::new(id, help, Command::Open(self))
    }
}
