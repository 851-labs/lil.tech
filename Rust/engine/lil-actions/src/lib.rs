//! Expose a chosen set of typed actions by name. A button can call the same
//! handler as a script, and clients can discover the names with [Catalog::actions].
//!
//! Use [Catalog::run] for line-oriented commands or [Catalog::run_with_text]
//! when any action takes a string. The `mcp` feature adds methods for serving
//! the catalog over standard input and output with the Model Context Protocol.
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
    /// Stable name used by scripts. [Catalog::new] checks its spelling and uniqueness.
    pub id: &'static str,
    /// Public explanation shown when a client lists actions.
    pub description: &'static str,
    /// Value passed to the app's handler when the caller supplies this ID.
    pub key: K,
    /// If true, callers must supply one string. If false, callers must omit it.
    pub takes_text: bool,
}

impl<K> Action<K> {
    /// Describe an action that takes no argument.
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

/// A validation error carrying the first invalid ID found by [Catalog::new].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogError {
    /// The ID violates the naming rules or exceeds the command length limit.
    InvalidId(&'static str),
    /// The runner uses this ID for the built-in `list` or `status` command.
    ReservedId(&'static str),
    /// An earlier action in the same catalog already uses this ID.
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

/// A lookup or argument failure skips the handler. A rejection preserves its error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeError<E> {
    /// No registered action exactly matches the supplied ID.
    UnknownAction,
    /// The caller omitted required text or supplied text to a parameterless action.
    InvalidArguments,
    /// The app ran the handler and returned this error.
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
    /// Validate and borrow the actions in registration order. An empty slice is valid.
    ///
    /// IDs must be unique and start with a lowercase ASCII letter. They may contain
    /// lowercase ASCII letters, ASCII digits and single hyphens between words.
    /// The runner reserves `list` and `status`. The ID and the separating space
    /// required for a text action must fit within [MAX_LINE_BYTES] bytes.
    ///
    /// Returns the first [CatalogError] encountered. Different IDs may share a key.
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

    /// Return the key for an exact ID match or `None` for an unknown ID.
    /// This includes keys for actions that require text. [Self::invoke_with_text]
    /// checks argument presence when dispatching the action.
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

    /// Call the handler once for an action that takes no argument.
    /// A text action returns [InvokeError::InvalidArguments]. Use
    /// [Self::invoke_with_text] to supply its argument.
    pub fn invoke<T, E>(
        &self,
        id: &str,
        apply: impl FnOnce(K) -> Result<T, E>,
    ) -> Result<T, InvokeError<E>> {
        self.invoke_with_text(id, None, |key, _| apply(key))
    }

    /// Call the handler once with the registered key and the original argument.
    /// Pass `Some("")` for an empty string and `None` to omit the argument.
    /// The catalog checks the ID and argument presence before calling the handler.
    /// The app decides which text values to accept.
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
