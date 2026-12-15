//! Expose a chosen set of typed actions by name. A button can call the same
//! handler as a script, and clients can discover the names with [Catalog::actions].
//!
//!     use lil_actions::{Action, Catalog};
//!
//!     #[derive(Clone, Copy)]
//!     enum Key { Toggle }
//!     const ACTIONS: &[Action<Key>] = &[Action::new("toggle", "Toggle hints", Key::Toggle)];
//!
//!     fn apply(hints: &mut bool, key: Key) -> Result<(), &'static str> {
//!         match key { Key::Toggle => *hints = !*hints }
//!         Ok(())
//!     }
//!
//!     let catalog = Catalog::new(ACTIONS).unwrap();
//!     let mut hints = false;
//!     apply(&mut hints, Key::Toggle).unwrap(); // A button
//!     catalog.invoke("toggle", |key| apply(&mut hints, key)).unwrap();
//!     assert!(!hints);
//!
//!     let mut output = Vec::new();
//!     catalog.run(&b"toggle\n"[..], &mut output, &mut hints, bool::to_string, apply).unwrap();
//!     assert_eq!(output, b"{\"ok\":true,\"status\":\"true\"}\n");

#![forbid(unsafe_code)]

mod headless;

pub use headless::MAX_LINE_BYTES;
use std::{collections::HashSet, fmt};

/// The ID is the external name. The typed key and its representation stay local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action<K> {
    pub id: &'static str,
    pub description: &'static str,
    pub key: K,
}

impl<K> Action<K> {
    pub const fn new(id: &'static str, description: &'static str, key: K) -> Self {
        Self {
            id,
            description,
            key,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogError {
    InvalidId(&'static str),
    ReservedId(&'static str),
    DuplicateId(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid action ID {id:?}"),
            Self::ReservedId(id) => write!(f, "reserved action ID {id:?}"),
            Self::DuplicateId(id) => write!(f, "duplicate action ID {id:?}"),
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeError<E> {
    UnknownAction,
    Rejected(E),
}

impl<E: fmt::Display> fmt::Display for InvokeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction => f.write_str("unknown action"),
            Self::Rejected(error) => error.fmt(f),
        }
    }
}

impl<E: fmt::Display + fmt::Debug> std::error::Error for InvokeError<E> {}

/// A validated view of the actions the app explicitly exposes.
#[derive(Debug, Clone, Copy)]
pub struct Catalog<'a, K> {
    actions: &'a [Action<K>],
}

impl<'a, K: Copy> Catalog<'a, K> {
    /// IDs begin with a lowercase ASCII letter and contain lowercase letters,
    /// digits and single hyphens between words. The runner reserves list and status.
    pub fn new(actions: &'a [Action<K>]) -> Result<Self, CatalogError> {
        let mut seen = HashSet::new();
        for action in actions {
            let id = action.id;
            if id.len() > MAX_LINE_BYTES
                || !id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                || !id.split('-').all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                })
            {
                return Err(CatalogError::InvalidId(id));
            }
            if matches!(id, "list" | "status") {
                return Err(CatalogError::ReservedId(id));
            }
            if !seen.insert(id) {
                return Err(CatalogError::DuplicateId(id));
            }
        }
        Ok(Self { actions })
    }

    /// Discovery preserves registration order.
    pub fn actions(&self) -> &'a [Action<K>] {
        self.actions
    }

    pub fn resolve(&self, id: &str) -> Option<K> {
        self.actions
            .iter()
            .find(|action| action.id == id)
            .map(|a| a.key)
    }

    /// Invoke the handler once for a known ID. Preserve its result or rejection.
    pub fn invoke<T, E>(
        &self,
        id: &str,
        apply: impl FnOnce(K) -> Result<T, E>,
    ) -> Result<T, InvokeError<E>> {
        let key = self.resolve(id).ok_or(InvokeError::UnknownAction)?;
        apply(key).map_err(InvokeError::Rejected)
    }
}
