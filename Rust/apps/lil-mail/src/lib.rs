//! Explicit reloads of trusted local Rust predicates on four fictional messages.
//! The compiler and program inherit the user's permissions. There is no sandbox.
//! Snapshot on request, run the build on a worker, finish on the UI thread.
#![forbid(unsafe_code)]

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(all(feature = "pane", target_os = "macos"))]
pub mod pane;

mod live;
mod messages;
mod program;
pub use live::LiveFilter;
pub use messages::MESSAGES;
use program::Program;

#[cfg(test)]
mod tests;

struct Version {
    revision: u64,
    ids: Vec<u8>,
    // Keep both the active and previous executables alive for rollback.
    _program: Option<Program>,
}

impl Default for Version {
    fn default() -> Self {
        Self {
            revision: 0,
            ids: vec![1, 4],
            _program: None,
        }
    }
}

/// The host owns editor state separately. Revision zero is the built-in work filter.
#[derive(Default)]
pub struct Filters {
    active: Version,
    previous: Option<Version>,
    attempt: u64,
    pending: Option<u64>,
    error: Option<String>,
}

/// An immutable snapshot. Move it to a worker and deliver its result to the host.
#[must_use]
pub struct Build {
    ticket: u64,
    source: String,
    expected: Option<Vec<u8>>,
}

#[must_use]
pub struct Checked {
    ticket: u64,
    result: io::Result<(Program, Vec<u8>)>,
}

impl Filters {
    pub fn ids(&self) -> &[u8] {
        &self.active.ids
    }

    pub fn revision(&self) -> u64 {
        self.active.revision
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Read only the named regular Rust file. Supply expected IDs to require an
    /// exact match in addition to checking the shape and range of the reply.
    pub fn request(&mut self, path: &Path, expected: Option<&[u8]>) -> io::Result<Build> {
        if self.pending() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "already building",
            ));
        }
        let source =
            snapshot(path, expected).inspect_err(|error| self.error = Some(error.to_string()))?;
        // Tickets distinguish concurrent panes even if both request revision one.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
        self.pending = Some(ticket);
        self.attempt += 1;
        self.error = None;
        Ok(Build {
            ticket,
            source,
            expected: expected.map(<[u8]>::to_vec),
        })
    }

    /// Returns true only if this pane accepted the new revision.
    pub fn finish(&mut self, checked: Checked) -> bool {
        if self.pending != Some(checked.ticket) {
            return false;
        }
        self.pending = None;
        match checked.result {
            Ok((program, ids)) => {
                let next = Version {
                    revision: self.attempt,
                    ids,
                    _program: Some(program),
                };
                self.previous = Some(std::mem::replace(&mut self.active, next));
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }

    pub fn can_rollback(&self) -> bool {
        !self.pending() && self.previous.is_some()
    }

    /// Restore one previous successful result. Never write to the source file.
    pub fn rollback(&mut self) -> bool {
        if !self.can_rollback() {
            return false;
        }
        self.active = self.previous.take().unwrap();
        self.error = None;
        true
    }
}

impl Build {
    /// Compile and run the snapshot. Call on a background executor.
    pub fn run(self) -> Checked {
        let result = Program::compile(self.ticket, self.source).and_then(|program| {
            let ids = program.preview()?;
            if let Some(expected) = self.expected
                && ids != expected
            {
                return Err(io::Error::other(format!(
                    "expected IDs {expected:?}, got {ids:?}"
                )));
            }
            Ok((program, ids))
        });
        Checked {
            ticket: self.ticket,
            result,
        }
    }
}

fn snapshot(path: &Path, expected: Option<&[u8]>) -> io::Result<String> {
    if expected.is_some_and(|ids| !valid(ids)) {
        return Err(io::Error::other("use unique ascending IDs from 1 to 4"));
    }
    if path.extension().is_none_or(|ext| ext != "rs") || !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("supply a regular .rs file"));
    }
    fs::read_to_string(path)
}

fn valid(ids: &[u8]) -> bool {
    ids.is_sorted_by(|a, b| a < b) && ids.iter().all(|id| MESSAGES.iter().any(|m| m.0 == *id))
}
