//! Explicitly reload a trusted local mail predicate while typing a draft.
//! See docs/experiments/mail-filter.md for instructions.
#![forbid(unsafe_code)]

use std::io::{self, BufRead};
use std::path::Path;
use std::sync::mpsc;
use std::thread;

use lil_mail::{Checked, Filters};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Editor {
    draft: String,
    caret: usize,
    selected_message: u8,
    scroll: usize,
    undo: Vec<(String, usize)>,
}

impl Editor {
    fn sample() -> Self {
        Self {
            draft: "See you at noon.".into(),
            caret: "See you at noon".len(),
            selected_message: 4,
            scroll: 18,
            undo: Vec::new(),
        }
    }

    fn insert(&mut self, text: &str) {
        self.undo.push((self.draft.clone(), self.caret));
        self.draft.insert_str(self.caret, text);
        self.caret += text.len();
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            (self.draft, self.caret) = previous;
        }
    }
}

enum Event {
    Command(String),
    Checked(Checked),
    Quit,
}

fn expected(text: &str) -> io::Result<Vec<u8>> {
    if text == "-" {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|id| {
            id.parse()
                .map_err(|_| io::Error::other("supply expected IDs or - for none"))
        })
        .collect()
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    let [_, source] = args.as_slice() else {
        return Err(io::Error::other("usage: mail-filter ./filter.rs"));
    };
    let mut editor = Editor::sample();
    let mut filters = Filters::default();
    let (tx, rx) = mpsc::channel();
    let input = tx.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if line == "quit" || input.send(Event::Command(line)).is_err() {
                break;
            }
        }
        let _ = input.send(Event::Quit);
    });
    println!(
        "Trusted local Rust only. Commands: reload 1,4 | rollback | type TEXT | undo | show | quit"
    );
    let mut quit = false;
    while !quit || filters.pending() {
        match rx.recv().unwrap() {
            Event::Command(line) => match line.split_once(' ').unwrap_or((&line, "")) {
                ("reload", ids) => {
                    match expected(ids)
                        .and_then(|ids| filters.request(Path::new(source), Some(&ids)))
                    {
                        Ok(build) => {
                            println!("Building filter");
                            let tx = tx.clone();
                            thread::spawn(move || {
                                let _ = tx.send(Event::Checked(build.run()));
                            });
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                }
                ("rollback", _) => {
                    if !filters.rollback() {
                        eprintln!("No previous revision available");
                    }
                }
                ("type", text) => editor.insert(text),
                ("undo", _) => editor.undo(),
                ("show", _) => {}
                _ => eprintln!("Unknown command"),
            },
            Event::Checked(result) => {
                if !filters.finish(result) {
                    eprintln!(
                        "Rejected edit: {}",
                        filters.last_error().unwrap_or("stale result")
                    );
                }
            }
            Event::Quit => quit = true,
        }
        println!(
            "Active revision {} {:?} draft={:?} caret={} selected={} scroll={} undo={}",
            filters.revision(),
            filters.ids(),
            editor.draft,
            editor.caret,
            editor.selected_message,
            editor.scroll,
            editor.undo.len()
        );
    }
    Ok(())
}
