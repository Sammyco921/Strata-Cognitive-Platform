use std::collections::BTreeMap;

use super::types::{Session, SessionId, SessionStatus};

#[derive(Debug, Clone)]
pub struct SessionManager {
    sessions: BTreeMap<SessionId, Session>,
    current_session_id: Option<SessionId>,
}

impl SessionManager {
    pub fn new() -> Self {
        SessionManager {
            sessions: BTreeMap::new(),
            current_session_id: None,
        }
    }

    pub fn create_session(&mut self, id: SessionId) -> &Session {
        let session = Session::new(id.clone());
        self.sessions.insert(id.clone(), session);
        self.current_session_id = Some(id.clone());
        self.sessions.get(&id).unwrap()
    }

    /// Insert a fully-formed session (used by import). Replaces any existing
    /// session with the same id and makes it current.
    pub fn insert_session(&mut self, session: Session) {
        let id = session.id.clone();
        self.sessions.insert(id.clone(), session);
        self.current_session_id = Some(id);
    }

    pub fn resume_session(&mut self, id: &SessionId) -> Option<&Session> {
        if let Some(session) = self.sessions.get(id) {
            if session.status != SessionStatus::Closed {
                self.current_session_id = Some(id.clone());
                return self.sessions.get(id);
            }
        }
        None
    }

    pub fn close_session(&mut self, id: &SessionId) {
        if let Some(session) = self.sessions.get_mut(id) {
            session.close();
        }
        if self.current_session_id == Some(id.clone()) {
            self.current_session_id = None;
        }
    }

    pub fn current_session(&self) -> Option<&Session> {
        self.current_session_id.as_ref().and_then(|id| self.sessions.get(id))
    }

    pub fn current_session_mut(&mut self) -> Option<&mut Session> {
        let id = self.current_session_id.clone()?;
        self.sessions.get_mut(&id)
    }

    pub fn get(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    pub fn all_sessions(&self) -> Vec<&Session> {
        self.sessions.values().collect()
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn has_active_session(&self) -> bool {
        self.current_session().is_some()
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_session() {
        let mut mgr = SessionManager::new();
        let session = mgr.create_session("s1".to_string());
        assert_eq!(session.id, "s1");
        assert!(mgr.has_active_session());
    }

    #[test]
    fn test_resume_session() {
        let mut mgr = SessionManager::new();
        mgr.create_session("s1".to_string());
        mgr.create_session("s2".to_string());

        let resumed = mgr.resume_session(&"s1".to_string());
        assert!(resumed.is_some());
        assert_eq!(resumed.unwrap().id, "s1");
        assert_eq!(mgr.current_session().unwrap().id, "s1");
    }

    #[test]
    fn test_close_session() {
        let mut mgr = SessionManager::new();
        mgr.create_session("s1".to_string());
        mgr.close_session(&"s1".to_string());
        assert!(!mgr.has_active_session());
        assert!(mgr.resume_session(&"s1".to_string()).is_none());
    }

    #[test]
    fn test_add_trace_to_current_session() {
        let mut mgr = SessionManager::new();
        mgr.create_session("s1".to_string());
        let session = mgr.current_session_mut().unwrap();
        session.add_trace("trace_1".to_string());
        assert_eq!(session.trace_ids.len(), 1);
        assert_eq!(session.metadata.kernel_call_count, 1);
    }

    #[test]
    fn test_session_deterministic_ordering() {
        let mut mgr = SessionManager::new();
        mgr.create_session("z".to_string());
        mgr.create_session("a".to_string());
        let all = mgr.all_sessions();
        assert_eq!(all[0].id, "a");
        assert_eq!(all[1].id, "z");
    }
}
