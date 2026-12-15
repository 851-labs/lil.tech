//! Build one trusted filter at a time. A save during a build supersedes that
//! result. The next build reads the latest version of the file.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

use crate::{Checked, Filters};

pub struct LiveFilter {
    filters: Filters,
    path: Option<PathBuf>,
    wake: fn(),
    worker: Option<(Receiver<Checked>, JoinHandle<()>)>,
    again: bool,
}

impl LiveFilter {
    pub fn new(path: Option<&Path>, wake: fn()) -> Self {
        Self {
            filters: Filters::default(),
            path: path.map(Path::to_owned),
            wake,
            worker: None,
            again: false,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn current(&self) -> &Filters {
        &self.filters
    }

    pub fn rollback(&mut self) -> bool {
        self.filters.rollback()
    }

    /// Return false for the built-in sample, which never compiles code.
    pub fn reload(&mut self) -> bool {
        let Some(path) = &self.path else { return false };
        if self.filters.pending() {
            self.again = true;
            return true;
        }
        if let Ok(build) = self.filters.request(path, None) {
            let (tx, rx) = mpsc::channel();
            let wake = self.wake;
            let worker = thread::spawn(move || {
                if tx.send(build.run()).is_ok() {
                    wake();
                }
            });
            self.worker = Some((rx, worker));
        }
        true
    }

    /// Call on a wake. When closed, drain the result without reading the file again.
    pub fn poll(&mut self, open: bool) -> bool {
        let Some((rx, _)) = &self.worker else {
            return false;
        };
        let Ok(result) = rx.try_recv() else {
            return false;
        };
        let (_, worker) = self.worker.take().unwrap();
        let _ = worker.join();
        let superseded = std::mem::take(&mut self.again);
        if !open || superseded {
            self.filters.pending = None;
            if open {
                self.reload();
            }
        } else {
            self.filters.finish(result);
        }
        true
    }
}

impl Drop for LiveFilter {
    fn drop(&mut self) {
        // At process exit let the temporary executable clean itself up.
        if let Some((_, worker)) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
