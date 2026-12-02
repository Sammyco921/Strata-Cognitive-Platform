//! # Phase M2 — Session Bridge
//!
//! Maps UiState chat sessions (by index) to runtime SessionIds.
//!
//! ## Responsibilities
//!
//! - Maintain chat_index ↔ SessionId mapping
//! - Generate deterministic SessionIds per chat
//! - Ensure isolation between concurrent chats

use std::collections::HashMap;

use crate::runtime::session_manager::SessionManager;
use crate::runtime::{OriginSource, SessionId};

/// Maps GUI chat indices to runtime SessionIds.
///
/// Stateless except for the mapping table.
/// Each chat gets a unique, stable SessionId for the lifetime of the mapping.
#[derive(Debug)]
pub struct SessionBridge {
    mapping: HashMap<usize, SessionId>,
}

impl SessionBridge {
    pub fn new() -> Self {
        SessionBridge {
            mapping: HashMap::new(),
        }
    }

    /// Resolve a chat_index to a SessionId.
    ///
    /// The first call for a given index creates and registers a new SessionId.
    /// Subsequent calls return the same SessionId.
    pub fn resolve(&mut self, chat_index: usize) -> SessionId {
        self.mapping
            .entry(chat_index)
            .or_insert_with(|| {
                SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", chat_index))
            })
            .clone()
    }

    /// Remove a chat's session mapping.
    ///
    /// Called when a chat is deleted or archived.
    pub fn remove(&mut self, chat_index: usize) {
        self.mapping.remove(&chat_index);
    }

    /// Check if a chat index has an existing mapping.
    pub fn contains(&self, chat_index: usize) -> bool {
        self.mapping.contains_key(&chat_index)
    }

    /// Return the number of active mappings.
    pub fn len(&self) -> usize {
        self.mapping.len()
    }

    /// Return true if no mappings exist.
    pub fn is_empty(&self) -> bool {
        self.mapping.is_empty()
    }
}

impl Default for SessionBridge {
    fn default() -> Self {
        SessionBridge::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_creates_new_id() {
        let mut bridge = SessionBridge::new();
        let id = bridge.resolve(0);
        assert!(id.0.contains("ui_chat_0"));
    }

    #[test]
    fn test_resolve_reuses_existing() {
        let mut bridge = SessionBridge::new();
        let first = bridge.resolve(0);
        let second = bridge.resolve(0);
        assert_eq!(first, second);
    }

    #[test]
    fn test_different_chats_different_ids() {
        let mut bridge = SessionBridge::new();
        let id0 = bridge.resolve(0);
        let id1 = bridge.resolve(1);
        assert_ne!(id0, id1);
    }

    #[test]
    fn test_remove_clears_mapping() {
        let mut bridge = SessionBridge::new();
        bridge.resolve(0);
        assert!(bridge.contains(0));
        bridge.remove(0);
        assert!(!bridge.contains(0));
    }

    #[test]
    fn test_new_bridge_is_empty() {
        let bridge = SessionBridge::new();
        assert!(bridge.is_empty());
        assert_eq!(bridge.len(), 0);
    }

    #[test]
    fn test_len_increases_with_resolve() {
        let mut bridge = SessionBridge::new();
        bridge.resolve(0);
        assert_eq!(bridge.len(), 1);
        bridge.resolve(1);
        assert_eq!(bridge.len(), 2);
        bridge.resolve(0); // duplicate does not increase len
        assert_eq!(bridge.len(), 2);
    }

    #[test]
    fn test_session_id_format() {
        let mut bridge = SessionBridge::new();
        let id = bridge.resolve(42);
        assert_eq!(id.0, "ui_chat_42");
    }
}
