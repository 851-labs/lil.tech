//! An interactive catalog of lil-ui controls. Each example keeps its own state.
mod catalog;
mod pages;
mod sections;
#[cfg(test)]
mod tests;
mod view;

use catalog::Page;
use lil_ui::{Action, App, Context, Event, Key, KeyPress, Ui, Window};
use pages::text;
use sections::Sections;
use std::collections::BTreeMap;
use std::time::Duration;

const FIND: u32 = 1;
const DEFAULT: (f32, f32) = (980., 680.);
const MINIMUM: (f32, f32) = (780., 570.);
const TITLE: &str = "Sample text";
const TAG: &str = "Styled text";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Open(Page),
    Find,
    Filter,
    ClearFilter,
    Next,
    Previous,
    NextCase,
    PreviousCase,
    Case,
    Copy(usize),
    RestoreText,
    Set(u32, usize),
    Reset,
    SetValue,
    Type,
    Select(Page, usize),
    Toggle(Page, usize),
    ClearSearch,
}

struct Playground {
    page: Page,
    query: String,
    focus: Option<u32>,
    values: [usize; Page::ALL.len()],
    sections: Sections,
    pending_copy: Option<String>,
    copied: Option<(Page, usize)>,
    copy_until: Duration,
    clock: Duration,
    states: BTreeMap<(Page, u32), usize>,
    inputs: BTreeMap<(Page, u32), String>,
    field: String,
    styled: String,
    search: String,
    document: String,
    revision: u64,
    plain_revision: u64,
    reduced_motion: bool,
}

impl Default for Playground {
    fn default() -> Self {
        Self {
            page: Page::Buttons,
            query: String::new(),
            focus: None,
            values: Page::ALL.map(Page::initial),
            sections: Sections::default(),
            pending_copy: None,
            copied: None,
            copy_until: Duration::ZERO,
            clock: Duration::ZERO,
            states: BTreeMap::new(),
            inputs: BTreeMap::new(),
            field: TITLE.into(),
            styled: TAG.into(),
            search: String::new(),
            document: text::SAMPLE.into(),
            revision: 0,
            plain_revision: 0,
            reduced_motion: false,
        }
    }
}

impl Playground {
    fn visible(&self) -> impl Iterator<Item = Page> + '_ {
        Page::ALL
            .into_iter()
            .filter(|page| page.matches(&self.query))
    }

    fn variant(&self, page: Page) -> usize {
        self.values[page as usize]
    }

    fn get(&self, id: u32) -> usize {
        self.states
            .get(&(self.page, id))
            .copied()
            .unwrap_or_default()
    }

    fn input(&self, id: u32) -> &str {
        self.inputs.get(&(self.page, id)).map_or("", String::as_str)
    }

    fn checked(&self, page: Page, bit: usize) -> bool {
        self.variant(page) & (1 << bit) != 0
    }

    fn changed(&self) -> bool {
        self.variant(self.page) != self.page.initial()
            || self.states.keys().any(|(page, _)| *page == self.page)
            || self.inputs.keys().any(|(page, _)| *page == self.page)
            || match self.page {
                Page::Search => !self.search.is_empty(),
                Page::Fields => self.field != TITLE || self.styled != TAG,
                Page::Editor => self.document != text::SAMPLE,
                _ => false,
            }
    }

    fn open(&mut self, page: Page) {
        let index = page.matching_case(&self.query).unwrap_or(0);
        self.page = page;
        self.sections.jump(page, index);
        self.query.clear();
        self.focus = Some(self.primary_focus());
    }

    fn primary_focus(&self) -> u32 {
        pages::cases(self.page)[self.sections.index]
            .field
            .unwrap_or(self.page.id())
    }

    fn navigate(&mut self, forward: bool) -> Result<(), String> {
        let pages: Vec<_> = self.visible().collect();
        let Some(i) = pages.iter().position(|p| *p == self.page) else {
            return Err("Clear the filter to see components.".into());
        };
        let step = if forward { 1 } else { pages.len() - 1 };
        self.page = pages[(i + step) % pages.len()];
        self.sections
            .jump(self.page, self.page.matching_case(&self.query).unwrap_or(0));
        self.focus = Some(self.page.id());
        Ok(())
    }

    fn filter(&mut self, query: &str) -> Result<(), String> {
        single_line(query)?;
        query.clone_into(&mut self.query);
        if let Some(page) = Page::ALL
            .into_iter()
            .find(|page| page.name().eq_ignore_ascii_case(query.trim()))
        {
            self.page = page;
        } else if !self.page.matches(query) {
            let first = self.visible().next();
            if let Some(page) = first {
                self.page = page;
            }
        }
        self.sections
            .jump(self.page, self.page.matching_case(query).unwrap_or(0));
        self.focus = Some(FIND);
        Ok(())
    }

    fn select(&mut self, page: Page, value: usize) -> Result<(), String> {
        if self.page != page || !page.matches(&self.query) {
            return Err("Choose a visible example first.".into());
        }
        let max = page.maximum().ok_or("Use type to edit this example.")?;
        if value > max {
            return Err(format!("Enter a value from 0 to {max}."));
        }
        self.values[page as usize] = value;
        Ok(())
    }

    fn replace_document(&mut self, draft: &str) {
        if self.document != draft {
            draft.clone_into(&mut self.document);
            self.revision += 1;
        }
    }

    fn reset(&mut self) {
        if self.page == Page::Editor {
            if !self.input(text::PLAIN).is_empty() {
                self.plain_revision += 1;
            }
            self.sections.jump(self.page, 0);
        }
        self.focus = Some(self.primary_focus());
        self.states.retain(|(page, _), _| *page != self.page);
        self.inputs.retain(|(page, _), _| *page != self.page);
        self.values[self.page as usize] = self.page.initial();
        match self.page {
            Page::Search => self.search.clear(),
            Page::Fields => {
                TITLE.clone_into(&mut self.field);
                TAG.clone_into(&mut self.styled);
            }
            Page::Editor => self.replace_document(text::SAMPLE),
            _ => {}
        }
    }

    fn search_result(&mut self, key: Key) -> bool {
        let results = text::search_results(&self.search);
        if results.is_empty() {
            return false;
        }
        let selected = self.variant(Page::Search);
        let at = results.iter().position(|i| *i == selected);
        let n = results.len();
        let index = match key {
            Key::Up => (at.unwrap_or(0) + n - 1) % n,
            Key::Down => at.map_or(0, |i| (i + 1) % n),
            Key::Enter => at.unwrap_or(0),
            _ => return false,
        };
        let result = results[index];
        if key == Key::Enter {
            self.focus = Some(text::SEARCH + 1 + result as u32);
        }
        self.select(Page::Search, result).is_ok()
    }

    fn update_input(&mut self, id: u32, value: &str) {
        let key = (self.page, id);
        if value.is_empty() {
            self.inputs.remove(&key);
        } else {
            value.clone_into(self.inputs.entry(key).or_default());
        }
    }

    fn type_text(&mut self, value: &str) -> Result<(), String> {
        if !self.page.matches(&self.query) {
            return Err("Choose a visible example first.".into());
        }
        if self.page != Page::Editor {
            single_line(value)?;
        }
        if value.contains('\0') {
            return Err("The document cannot contain a null character.".into());
        }
        let id = pages::cases(self.page)[self.sections.index]
            .field
            .ok_or("Choose a case with an editable field first.")?;
        match id {
            text::FIELD => value.clone_into(&mut self.field),
            text::STYLED => value.clone_into(&mut self.styled),
            text::SEARCH => value.clone_into(&mut self.search),
            text::EDITOR => self.replace_document(value),
            text::PLAIN if self.input(id) != value => {
                self.plain_revision += 1;
                self.update_input(id, value);
            }
            _ => self.update_input(id, value),
        }
        Ok(())
    }
}

fn single_line(value: &str) -> Result<(), String> {
    if value.contains(['\n', '\r', '\0']) {
        return Err("Enter one line of text.".into());
    }
    Ok(())
}

impl App for Playground {
    type Action = Command;
    const ACTIONS: &'static [Action<Command>] = &[
        Page::Buttons.action(),
        Page::Switches.action(),
        Page::Segments.action(),
        Page::Menus.action(),
        Page::Custom.action(),
        Page::Fields.action(),
        Page::Search.action(),
        Page::Editor.action(),
        Page::Symbols.action(),
        Page::Colors.action(),
        Page::Typography.action(),
        Page::Glass.action(),
        Page::Window.action(),
        Action::text("filter", "Filter the component list.", Command::Filter),
        Action::new(
            "clear-filter",
            "Show every component.",
            Command::ClearFilter,
        ),
        Action::new("find", "Focus the component search field.", Command::Find),
        Action::new("next", "Select the next visible component.", Command::Next),
        Action::new(
            "previous",
            "Select the previous visible component.",
            Command::Previous,
        ),
        Action::new(
            "reset",
            "Reset all cases on the current page.",
            Command::Reset,
        ),
        Action::new(
            "next-case",
            "Move to the next case on this page.",
            Command::NextCase,
        ),
        Action::new(
            "previous-case",
            "Move to the previous case on this page.",
            Command::PreviousCase,
        ),
        Action::text(
            "case",
            "Jump to a case by title or one-based number.",
            Command::Case,
        ),
        Action::text(
            "set-value",
            "Set this page’s primary value, zero-based choice or switch bits.",
            Command::SetValue,
        ),
        Action::text(
            "type",
            "Replace the editable text in the current case.",
            Command::Type,
        ),
    ];

    fn view(&self, ui: &mut Ui<Command>) {
        view::draw(self, ui);
    }

    fn update(&mut self, command: Command) -> Result<(), String> {
        use Command::*;
        match command {
            Open(page) => self.open(page),
            Find => self.focus = Some(FIND),
            ClearFilter => self.filter("")?,
            Next | Previous => self.navigate(command == Next)?,
            NextCase => self.choose_case(self.sections.index + 1)?,
            RestoreText => {
                self.replace_document(text::SAMPLE);
                self.focus = Some(text::EDITOR);
            }
            Copy(index) => {
                self.pending_copy = Some(pages::cases(self.page)[index].code.to_owned());
                self.copied = Some((self.page, index));
                self.copy_until = self.clock.saturating_add(Duration::from_millis(1200));
            }
            PreviousCase => self.choose_case(
                self.sections
                    .index
                    .checked_sub(1)
                    .ok_or("Already at the first case.")?,
            )?,
            Set(id, value) => {
                if value == 0 {
                    self.states.remove(&(self.page, id));
                } else {
                    self.states.insert((self.page, id), value);
                }
            }
            Reset if self.page.matches(&self.query) => self.reset(),
            Reset => return Err("Choose a visible example first.".into()),
            Select(page, value) => self.select(page, value)?,
            Toggle(page, bit) => self.select(page, self.variant(page) ^ (1 << bit))?,
            ClearSearch => {
                self.search.clear();
                self.focus = Some(text::SEARCH);
            }
            Filter | SetValue | Type | Case => return Err("Supply a value for this action.".into()),
        }
        Ok(())
    }

    fn invoke(&mut self, command: Command, argument: Option<&str>) -> Result<String, String> {
        match (command, argument) {
            (Command::Case, Some(value)) => self.case_named(value)?,
            (Command::Filter, Some(value)) => self.filter(value)?,
            (Command::Type, Some(value)) => self.type_text(value)?,
            (Command::SetValue, Some(value)) => self.select(
                self.page,
                value.parse().map_err(|_| "Enter a whole number.")?,
            )?,
            (_, None) => self.update(command)?,
            _ => return Err("This action takes no argument.".into()),
        }
        Ok(self.status())
    }

    fn status(&self) -> String {
        let count = self.visible().count();
        if count == 0 {
            return "page=none value=0 matches=0 modified=false case=0".into();
        }
        format!(
            "page={} value={} matches={} modified={} case={}",
            self.page.action().id,
            self.variant(self.page),
            count,
            self.changed(),
            self.sections.index + 1,
        )
    }

    fn event(&mut self, event: &Event, cx: Context) -> bool {
        match event {
            Event::Resize { .. } => self.sections.resize(self.page, view::viewport(cx.bounds)),
            Event::Scroll { x, y, delta }
                if self.sections.viewport.contains(*x, *y) && self.page.matches(&self.query) =>
            {
                self.sections
                    .scroll_to(self.page, self.sections.offset + delta);
            }
            Event::Input(input) if self.page.matches(&self.query) => {
                return self.sections.pointer(self.page, *input);
            }
            Event::Edit { id: FIND, text } => return self.filter(text).is_ok(),
            Event::Edit { id, text: value } => {
                let field = match (*id, self.page) {
                    (text::FIELD, Page::Fields) => &mut self.field,
                    (text::STYLED, Page::Fields) => &mut self.styled,
                    (text::EDITOR, Page::Editor) => &mut self.document,
                    (text::SEARCH, Page::Search) => &mut self.search,
                    _ if pages::cases(self.page)
                        .iter()
                        .any(|case| case.field == Some(*id)) =>
                    {
                        self.update_input(*id, value);
                        return true;
                    }
                    _ => return false,
                };
                field.clone_from(value);
            }
            Event::Submit(FIND) if self.page.matches(&self.query) => self.open(self.page),
            Event::Submit(text::SEARCH) => return self.search_result(Key::Enter),
            Event::Submit(id @ (text::FIELD | text::STYLED)) => {
                self.sections
                    .reveal(self.page, usize::from(*id == text::FIELD));
                self.focus = Some(self.primary_focus());
            }
            Event::Key(key) if key.key == Key::Escape => {
                if cx.focused == Some(text::SEARCH) && !self.search.is_empty() {
                    return self.update(Command::ClearSearch).is_ok();
                }
                if cx.focused == Some(text::COMPACT) && !self.input(text::COMPACT).is_empty() {
                    self.inputs.remove(&(self.page, text::COMPACT));
                    return true;
                }
                if !self.query.is_empty() {
                    return self.filter("").is_ok();
                }
                return false;
            }
            Event::Key(key)
                if !key.command
                    && !key.control
                    && !key.alt
                    && !key.shift
                    && matches!(key.key, Key::Up | Key::Down) =>
            {
                if cx.focused == Some(text::SEARCH) {
                    return self.search_result(key.key);
                }
                if cx.focused != Some(FIND) && cx.focused != Some(self.page.id()) {
                    return false;
                }
                if self.navigate(key.key == Key::Down).is_err() {
                    return false;
                }
                if cx.focused == Some(FIND) {
                    self.focus = Some(FIND);
                }
            }
            _ => return false,
        }
        true
    }

    fn shortcut(&self, key: KeyPress) -> Option<Command> {
        if !key.shift && !key.control && !key.alt && !key.command {
            return match key.key {
                Key::PageDown => Some(Command::NextCase),
                Key::PageUp => Some(Command::PreviousCase),
                _ => None,
            };
        }
        if key.command && key.alt && !key.shift && !key.control {
            return match key.key {
                Key::Down => Some(Command::NextCase),
                Key::Up => Some(Command::PreviousCase),
                _ => None,
            };
        }
        if !key.command || key.alt || key.control || key.shift || key.repeated {
            return None;
        }
        match key.key {
            Key::Char('f') => Some(Command::Find),
            Key::Char('[') => Some(Command::Previous),
            Key::Char(']') => Some(Command::Next),
            _ => None,
        }
    }

    fn take_focus(&mut self) -> Option<u32> {
        self.focus.take()
    }

    fn take_clipboard_text(&mut self) -> Option<String> {
        self.pending_copy.take()
    }

    fn animate(&mut self, at: Duration, reduced_motion: bool) -> bool {
        self.reduced_motion = reduced_motion;
        self.clock = at;
        if at >= self.copy_until {
            self.copied = None;
        }
        self.copied.is_some()
    }
}

fn main() -> Result<(), String> {
    Window::new("UI Playground", DEFAULT.0, DEFAULT.1)
        .unified_titlebar()
        .min_size(MINIMUM.0, MINIMUM.1)
        .run(Playground::default())
}
