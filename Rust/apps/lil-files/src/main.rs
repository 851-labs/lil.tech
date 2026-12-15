//! A read-only file browser. Start with generated data or pass `--directory PATH`
//! before the standard window options. Pins live only in the open folder's model.

mod browser;
mod folder;
mod view;

#[cfg(test)]
mod tests;

use browser::{Browser, Command, Command::*, FIRST_ID, ROW};
use folder::Sort::{Kind, Name, Size};
use lil_ui::{Action, App, Context, Event, Input, Key, KeyPress, Ui, Window};
use std::time::Duration;
use view::{Layout, SEARCH};

impl App for Browser {
    type Action = Command;
    const ACTIONS: &'static [Action<Command>] = &[
        Action::new("next", "Select the next item", Step(1)),
        Action::new("previous", "Select the previous item", Step(-1)),
        Action::new("first", "Select the first item", First),
        Action::new("last", "Select the last item", Last),
        Action::new("page-up", "Move the selection up a page", Page(-1)),
        Action::new("page-down", "Move the selection down a page", Page(1)),
        Action::new(
            "scroll-down",
            "Scroll down a page without selecting",
            Scroll(1),
        ),
        Action::new(
            "scroll-up",
            "Scroll up a page without selecting",
            Scroll(-1),
        ),
        Action::new("reveal", "Reveal the selection", Reveal),
        Action::new("sort-name", "Sort by name or reverse the order", Sort(Name)),
        Action::new("sort-kind", "Sort by kind or reverse the order", Sort(Kind)),
        Action::new("sort-size", "Sort by size or reverse the order", Sort(Size)),
        Action::text("filter", "Match names in the open folder", Filter),
        Action::new("folders-only", "Show only matching folders", Folders),
        Action::new("show-all", "Remove all filters", ShowAll),
        Action::new("pin", "Pin or unpin the selected item in this view", Pin),
        Action::new("open", "Enter the selected folder", Open),
        Action::new("back", "Go back to the previous folder", Back),
    ];

    fn take_focus(&mut self) -> Option<u32> {
        self.focus.take()
    }

    fn update(&mut self, action: Command) -> Result<(), String> {
        self.apply(action)
    }

    fn invoke(&mut self, action: Command, argument: Option<&str>) -> Result<String, String> {
        if action == Filter {
            let query = argument.ok_or("Missing search text")?;
            if query.contains(char::is_control) {
                return Err("Use a single line".into());
            }
            self.filter(query.to_owned(), self.folder.folders_only);
        } else {
            self.apply(action)?;
        }
        Ok(self.status())
    }

    fn status(&self) -> String {
        let f = &self.folder;
        format!(
            "total={} shown={} selected={} first={} built={} pins={} sort={:?} descending={}",
            f.count(),
            f.len(),
            f.selected.unwrap_or(0),
            self.list.visible(0).start,
            self.rows().len(),
            f.pins.len(),
            f.sort,
            f.descending
        )
    }

    fn shortcut(&self, key: KeyPress) -> Option<Command> {
        if key.alt || key.control || key.shift {
            return None;
        }
        if key.command {
            return match key.key {
                Key::Up if !key.repeated => Some(Back),
                Key::Down if !key.repeated => Some(Open),
                Key::Char('d') if !key.repeated => Some(Pin),
                _ => None,
            };
        }
        Some(match key.key {
            Key::Down => Step(1),
            Key::Up => Step(-1),
            Key::Home => First,
            Key::End => Last,
            Key::PageDown => Page(1),
            Key::PageUp => Page(-1),
            Key::Right if !key.repeated && self.can_open() => Open,
            Key::Left if !key.repeated && self.can_go_back() => Back,
            Key::Escape if !self.folder.query.is_empty() || self.folder.folders_only => ShowAll,
            _ => return None,
        })
    }

    fn event(&mut self, event: &Event, cx: Context) -> bool {
        match event {
            Event::Resize { .. } => self.resize(Layout::new(cx.bounds).list),
            Event::Scroll { x, y, delta } if self.viewport.contains(*x, *y) => {
                return self.list.scroll_by(f64::from(*delta));
            }
            Event::Edit { id: SEARCH, text } => self.filter(text.clone(), self.folder.folders_only),
            Event::Submit(SEARCH) => return self.apply(First).is_ok(),
            Event::Key(key)
                if key.key == Key::Char('f')
                    && key.command
                    && !key.shift
                    && !key.control
                    && !key.alt
                    && !key.repeated =>
            {
                self.focus = Some(SEARCH);
            }
            Event::Key(key)
                if key.key == Key::Escape
                    && (self.drag.captured() || self.thumb_grab.is_some()) =>
            {
                self.pointer(Input::Cancel, cx);
            }
            Event::Key(key)
                if key.key == Key::Enter
                    && !key.command
                    && !key.alt
                    && !key.control
                    && !key.shift
                    && !key.repeated
                    && self.can_open()
                    && cx
                        .focused
                        .is_none_or(|id| id >= FIRST_ID && self.folder.active() == Some(id)) =>
            {
                return self.apply(Open).is_ok();
            }
            Event::Input(pointer) => return self.pointer(*pointer, cx),
            _ => return false,
        }
        true
    }

    fn view(&self, ui: &mut Ui<Command>) {
        view::draw(ui, self);
    }
}

impl Browser {
    fn pointer(&mut self, input: Input, cx: Context) -> bool {
        let p = Layout::new(cx.bounds);
        match input {
            Input::Activate(_) => {
                // Native buttons and the search field bypass canvas presses.
                // Their clicks still interrupt a pending row double-click.
                self.last_click = None;
                false
            }
            Input::Press { x, y } => {
                self.drag.cancel();
                self.held = self.hit(x, y);
                self.thumb_grab = None;
                self.last_click = self.last_click.filter(|(id, _)| Some(*id) == self.held);
                if p.rail.contains(x, y)
                    && let Some(thumb) = p.thumb(self)
                {
                    if (thumb.y..thumb.bottom()).contains(&y) {
                        self.thumb_grab = Some(y - thumb.y);
                    } else {
                        self.list
                            .scroll_by(f64::from((y - thumb.y).signum() * p.rail.h));
                    }
                    return true;
                }
                if self.held.is_some() {
                    self.drag.press(cx.at, [x, y], [x - 18., y - ROW / 2.]);
                }
                // Let the normal button handle a click and its focus ring.
                false
            }
            Input::Move {
                x,
                y,
                pressed: true,
            } => {
                if let Some(grab) = self.thumb_grab
                    && let Some(thumb) = p.thumb(self)
                {
                    let fraction = (y - p.rail.y - grab) / (p.rail.h - thumb.h);
                    self.list
                        .set_offset(f64::from(fraction) * self.list.max_offset());
                    return true;
                }
                self.drag.update(cx.at, [x, y]).is_some_and(|s| s.dragging)
            }
            Input::Cancel | Input::Move { pressed: false, .. } => {
                let dragging = self.drag.dragging();
                let interrupted = self.drag.cancel();
                self.thumb_grab = None;
                self.held = None;
                if interrupted || input == Input::Cancel {
                    self.last_click = None;
                }
                dragging
            }
            Input::Release { x, y } => {
                if self.thumb_grab.take().is_some() {
                    return true;
                }
                let Some(id) = self.held.take() else {
                    return false;
                };
                let Some(end) = self.drag.release(cx.at, [x, y]) else {
                    return true;
                };
                if end.dragging {
                    self.last_click = None;
                    if p.pins.contains(x, y) {
                        self.folder.pin(id);
                    }
                    return true;
                }
                if self.hit(x, y) == Some(id) {
                    let recent = self.last_click.replace((id, cx.at));
                    if recent.is_some_and(|(last, t)| {
                        last == id && cx.at.saturating_sub(t) <= Duration::from_millis(400)
                    }) && self.folder.active() == Some(id)
                        && self.can_open()
                    {
                        self.last_click = None;
                        return self.apply(Open).is_ok();
                    }
                } else {
                    self.last_click = None;
                }
                false
            }
            _ => false,
        }
    }
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1).peekable();
    let path = if args.next_if(|arg| arg == "--directory").is_some() {
        Some(args.next().ok_or("Expected --directory PATH")?.into())
    } else {
        None
    };
    let options = args
        .map(|arg| arg.into_string().map_err(|_| "Invalid option"))
        .collect::<Result<Vec<_>, _>>()?;
    Window::new("Files", 960., 646.)
        .unified_titlebar()
        .min_size(640., 440.)
        .run_with(Browser::new(path)?, options)
}
