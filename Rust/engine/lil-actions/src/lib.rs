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
#[cfg(feature = "mcp")]
mod mcp;
#[cfg(feature = "mcp")]
pub use mcp::MAX_MCP_BYTES;

pub use headless::MAX_LINE_BYTES;
use std::{collections::HashSet, fmt};

/// The ID is the external name. The typed key and its representation stay local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action<K> {
    pub id: &'static str,
    pub description: &'static str,
    pub key: K,
    /// Only these actions require an explicit string argument.
    pub takes_text: bool,
}

impl<K> Action<K> {
    pub const fn new(id: &'static str, description: &'static str, key: K) -> Self {
        Self {
            id,
            description,
            key,
            takes_text: false,
        }
    }

    /// Opt in to a single required text argument. The empty string is valid.
    pub const fn text(id: &'static str, description: &'static str, key: K) -> Self {
        Self {
            id,
            description,
            key,
            takes_text: true,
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
    InvalidArguments,
    Rejected(E),
}

impl<E: fmt::Display> fmt::Display for InvokeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction => f.write_str("unknown action"),
            Self::InvalidArguments => f.write_str("arguments do not match the action"),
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
            if id.len() + usize::from(action.takes_text) > MAX_LINE_BYTES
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
        self.find(id).map(|a| a.key)
    }

    fn find(&self, id: &str) -> Option<&Action<K>> {
        self.actions.iter().find(|action| action.id == id)
    }

    fn require_plain(&self) -> std::io::Result<()> {
        if self.actions.iter().any(|a| a.takes_text) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "catalog has text actions, use the corresponding _with_text runner",
            ));
        }
        Ok(())
    }

    /// Invoke the handler once for a known ID. Preserve its result or rejection.
    pub fn invoke<T, E>(
        &self,
        id: &str,
        apply: impl FnOnce(K) -> Result<T, E>,
    ) -> Result<T, InvokeError<E>> {
        self.invoke_with_text(id, None, |key, _| apply(key))
    }

    /// Validate argument presence before passing a key and its text to the app.
    pub fn invoke_with_text<'t, T, E>(
        &self,
        id: &str,
        text: Option<&'t str>,
        apply: impl FnOnce(K, Option<&'t str>) -> Result<T, E>,
    ) -> Result<T, InvokeError<E>> {
        let action = self.find(id).ok_or(InvokeError::UnknownAction)?;
        if action.takes_text != text.is_some() {
            return Err(InvokeError::InvalidArguments);
        }
        apply(action.key, text).map_err(InvokeError::Rejected)
    }
}
