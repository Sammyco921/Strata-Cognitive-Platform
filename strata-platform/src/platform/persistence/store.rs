use std::collections::BTreeMap;

use crate::platform::session::types::{Session, SessionId};

pub trait SessionStore {
    fn save(&mut self, session: Session);
    fn load(&self, id: &SessionId) -> Option<&Session>;
    fn all(&self) -> Vec<&Session>;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool;
}

#[derive(Debug, Clone)]
pub struct InMemorySessionStore {
    sessions: BTreeMap<SessionId, Session>,
}

impl InMemorySessionStore {
    pub fn new() -> Self {
        InMemorySessionStore {
            sessions: BTreeMap::new(),
        }
    }
}

impl Default for InMemorySessionStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionStore for InMemorySessionStore {
    fn save(&mut self, session: Session) {
        let id = session.id.clone();
        self.sessions.insert(id, session);
    }

    fn load(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    fn all(&self) -> Vec<&Session> {
        self.sessions.values().collect()
    }

    fn len(&self) -> usize {
        self.sessions.len()
    }

    fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_and_load() {
        let mut store = InMemorySessionStore::new();
        let session = Session::new("s1".to_string());
        store.save(session);
        let loaded = store.load(&"s1".to_string());
        assert!(loaded.is_some());
        assert_eq!(loaded.unwrap().id, "s1");
    }

    #[test]
    fn test_all_returns_sorted() {
        let mut store = InMemorySessionStore::new();
        store.save(Session::new("z".to_string()));
        store.save(Session::new("a".to_string()));
        let all = store.all();
        assert_eq!(all[0].id, "a");
        assert_eq!(all[1].id, "z");
    }

    #[test]
    fn test_empty_store() {
        let store: InMemorySessionStore = InMemorySessionStore::new();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }
}
