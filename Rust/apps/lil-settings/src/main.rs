//! An in-memory preferences window. Every setting changes this window itself.

mod model;
#[cfg(test)]
mod tests;
mod view;

use lil_ui::{Action, App, Context, Event, Key, KeyPress, Ui, Window};
use model::{Command, Page, Settings, Switch, Theme};

impl App for Settings {
    type Action = Command;
    const ACTIONS: &'static [Action<Command>] = &[
        Action::new("general", "Open General.", Command::Open(Page::General)),
        Action::new(
            "accessibility",
            "Open Accessibility.",
            Command::Open(Page::Accessibility),
        ),
        Action::new(
            "appearance",
            "Open Appearance.",
            Command::Open(Page::Appearance),
        ),
        Action::new("layout", "Open Layout.", Command::Open(Page::Layout)),
        Action::new(
            "organization",
            "Open Organization.",
            Command::Open(Page::Organization),
        ),
        Action::new(
            "all-settings",
            "Open All Settings.",
            Command::Open(Page::All),
        ),
        Action::new(
            "changes",
            "Review changed settings.",
            Command::Open(Page::Changes),
        ),
        Action::new("about", "About this demo.", Command::Open(Page::About)),
        Action::new("back", "Return to the previous page.", Command::Back),
        Action::new("forward", "Return to the next page.", Command::Forward),
        Action::new("find", "Focus search.", Command::Find),
        Action::text(
            "filter",
            "Search settings by name or description.",
            Command::Filter,
        ),
        Action::new("clear-filter", "Show all settings.", Command::ClearFilter),
        Action::new(
            "changed-only",
            "Toggle the filter for non-default settings.",
            Command::ChangedOnly,
        ),
        Action::new(
            "theme-ocean",
            "Apply the Ocean color theme.",
            Command::Theme(Theme::Ocean),
        ),
        Action::new(
            "theme-pine",
            "Apply the Pine color theme.",
            Command::Theme(Theme::Pine),
        ),
        Action::new(
            "theme-plum",
            "Apply the Plum color theme.",
            Command::Theme(Theme::Plum),
        ),
        Action::new(
            "toggle-contrast",
            "Toggle high contrast.",
            Command::Toggle(Switch::Contrast),
        ),
        Action::new(
            "toggle-compact",
            "Toggle compact spacing.",
            Command::Toggle(Switch::Compact),
        ),
        Action::new(
            "toggle-descriptions",
            "Show or hide setting descriptions.",
            Command::Toggle(Switch::Descriptions),
        ),
        Action::new(
            "toggle-sort",
            "Toggle alphabetical order.",
            Command::Toggle(Switch::Alphabetical),
        ),
        Action::new(
            "reset-defaults",
            "Restore the original preferences.",
            Command::Reset,
        ),
    ];

    fn view(&self, ui: &mut Ui<Command>) {
        view::draw(self, ui);
    }

    fn update(&mut self, command: Command) -> Result<(), String> {
        self.apply(command)
    }

    fn invoke(&mut self, command: Command, argument: Option<&str>) -> Result<String, String> {
        match (command, argument) {
            (Command::Filter, Some(text)) => self.filter(text)?,
            (_, None) => self.update(command)?,
            _ => return Err("Only filter accepts text.".into()),
        }
        Ok(self.status())
    }

    fn status(&self) -> String {
        let p = self.prefs;
        let visible = self
            .visible()
            .iter()
            .map(|row| row.label())
            .collect::<Vec<_>>();
        format!(
            "page={} theme={} contrast={} compact={} descriptions={} alphabetical={} changed_only={} visible=[{}]",
            self.current().name(),
            p.theme.name(),
            p.contrast,
            p.compact,
            p.descriptions,
            p.alphabetical,
            self.changed_only,
            visible.join(", ")
        )
    }

    fn event(&mut self, event: &Event, _: Context) -> bool {
        if let Event::Edit {
            id: view::SEARCH,
            text,
        } = event
        {
            return self.filter(text).is_ok();
        }
        false
    }

    fn shortcut(&self, key: KeyPress) -> Option<Command> {
        if key.command && !(key.control || key.alt || key.shift || key.repeated) {
            return match key.key {
                Key::Char('f') => Some(Command::Find),
                Key::Char('[') if !self.back.is_empty() => Some(Command::Back),
                Key::Char(']') if !self.forward.is_empty() => Some(Command::Forward),
                _ => None,
            };
        }
        (key == KeyPress::new(Key::Escape) && self.filtered()).then_some(Command::ClearFilter)
    }

    fn take_focus(&mut self) -> Option<u32> {
        std::mem::take(&mut self.focus_search).then_some(view::SEARCH)
    }
}

fn main() -> Result<(), String> {
    Window::new("Settings", 740., 552.)
        .unified_titlebar()
        .min_size(400., 500.)
        .run(Settings::default())
}
