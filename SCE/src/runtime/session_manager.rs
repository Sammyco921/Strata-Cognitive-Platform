//! # SessionManager — Phase K
//!
//! Maintain session identity across all input sources.
//!
//! ## Responsibilities
//!
//! - Assign SessionId per user/channel/device
//! - Track active sessions
//! - Attach session metadata to every ControlIntent
//! - Maintain session lifecycle (start, active, idle, closed)
//!
//! ## Rules
//!
//! - SessionManager does NOT store task memory
//! - SessionManager is NOT the Memory system
//! - It is purely identity + routing context

use crate::runtime::{OriginSource, SessionId};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Possible states of a session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionState {
    /// Session was just created.
    Active,
    /// Session has been idle.
    Idle,
    /// Session was explicitly closed.
    Closed,
}

/// A session representing a user or channel.
#[derive(Debug, Clone)]
pub struct Session {
    pub session_id: SessionId,
    pub origin_source: OriginSource,
    pub state: SessionState,
    pub created_at: u64,
    pub last_active_at: u64,
    pub context_tag: Option<String>,
}

impl Session {
    pub fn new(id: SessionId, source: OriginSource) -> Self {
        let now = timestamp_secs();
        Session {
            session_id: id,
            origin_source: source,
            state: SessionState::Active,
            created_at: now,
            last_active_at: now,
            context_tag: None,
        }
    }

    pub fn touch(&mut self) {
        self.last_active_at = timestamp_secs();
        self.state = SessionState::Active;
    }

    pub fn close(&mut self) {
        self.state = SessionState::Closed;
    }

    pub fn mark_idle(&mut self) {
        self.state = SessionState::Idle;
    }
}

/// Manages session identity and lifecycle.
#[derive(Debug)]
pub struct SessionManager {
    sessions: HashMap<SessionId, Session>,
    idle_timeout_secs: u64,
    /// session_id → user_id binding table.
    /// Every session must resolve to exactly one user_id.
    user_bindings: HashMap<String, String>,
}

impl SessionManager {
    pub fn new() -> Self {
        SessionManager {
            sessions: HashMap::new(),
            idle_timeout_secs: 300,
            user_bindings: HashMap::new(),
        }
    }

    pub fn with_idle_timeout(mut self, secs: u64) -> Self {
        self.idle_timeout_secs = secs;
        self
    }

    /// Get or create a session for the given source.
    pub fn get_or_create(&mut self, id: &SessionId, source: &OriginSource) -> &mut Session {
        if !self.sessions.contains_key(id) {
            self.sessions.insert(
                id.clone(),
                Session::new(id.clone(), source.clone()),
            );
        }
        let session = self.sessions.get_mut(id).unwrap();
        session.touch();
        session
    }

    /// Get an existing session by ID.
    pub fn get(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    /// Get a mutable reference to an existing session.
    pub fn get_mut(&mut self, id: &SessionId) -> Option<&mut Session> {
        self.sessions.get_mut(id)
    }

    /// Close a session.
    pub fn close_session(&mut self, id: &SessionId) {
        if let Some(session) = self.sessions.get_mut(id) {
            session.close();
        }
    }

    /// Remove a closed session.
    pub fn remove_session(&mut self, id: &SessionId) {
        self.sessions.remove(id);
    }

    /// Mark idle sessions based on timeout.
    pub fn mark_idle_sessions(&mut self) {
        let now = timestamp_secs();
        for session in self.sessions.values_mut() {
            if session.state == SessionState::Active
                && now - session.last_active_at >= self.idle_timeout_secs
            {
                session.mark_idle();
            }
        }
    }

    /// Return the number of active sessions.
    pub fn active_count(&self) -> usize {
        self.sessions
            .values()
            .filter(|s| s.state == SessionState::Active)
            .count()
    }

    /// Return the total number of tracked sessions.
    pub fn total_count(&self) -> usize {
        self.sessions.len()
    }

    /// Bind a session_id to a user_id.
    ///
    /// Once bound, the session always resolves to exactly one user.
    /// Panics if the session_id is already bound to a different user.
    pub fn bind_session(&mut self, session_id: &SessionId, user_id: &str) {
        if let Some(existing) = self.user_bindings.get(&session_id.0) {
            assert_eq!(existing, user_id, "session already bound to a different user");
        }
        self.user_bindings.insert(session_id.0.clone(), user_id.to_string());
    }

    /// Resolve the user_id that owns a session.
    ///
    /// Returns None if the session is not bound to any user.
    pub fn resolve_user(&self, session_id: &SessionId) -> Option<&str> {
        self.user_bindings.get(&session_id.0).map(|s| s.as_str())
    }

    /// Validate that a session_id is bound to the expected user_id.
    ///
    /// Returns Ok(()) if the binding exists and matches.
    /// Returns Err with a message if not bound or mismatched.
    pub fn validate_ownership(&self, session_id: &SessionId, expected_user: &str) -> Result<(), String> {
        match self.user_bindings.get(&session_id.0) {
            Some(actual) => {
                if actual == expected_user {
                    Ok(())
                } else {
                    Err(format!(
                        "session {} belongs to user {}, not {}",
                        session_id.0, actual, expected_user
                    ))
                }
            }
            None => Err(format!(
                "session {} is not bound to any user",
                session_id.0
            )),
        }
    }

    /// Remove a user binding (e.g., on logout).
    pub fn unbind_session(&mut self, session_id: &SessionId) {
        self.user_bindings.remove(&session_id.0);
    }

    /// Generate a SessionId from an origin source and optional identifier.
    pub fn generate_id(source: &OriginSource, identifier: &str) -> SessionId {
        SessionId(format!("{}_{}", source_tag(source), identifier))
    }

    /// Return all tracked session IDs.
    pub fn all_session_ids(&self) -> Vec<String> {
        self.sessions.keys().map(|s| s.0.clone()).collect()
    }

    /// Get the context tag for a session by string ID.
    pub fn get_context_tag(&self, session_id: &str) -> Option<&str> {
        let sid = SessionId(session_id.to_string());
        self.sessions.get(&sid).and_then(|s| s.context_tag.as_deref())
    }

    /// Set the context tag for a session by string ID.
    pub fn set_context_tag(&mut self, session_id: &SessionId, tag: &str) {
        if let Some(session) = self.sessions.get_mut(session_id) {
            session.context_tag = Some(tag.to_string());
        }
    }
}

fn source_tag(source: &OriginSource) -> &str {
    match source {
        OriginSource::Cli => "cli",
        OriginSource::Ui => "ui",
        OriginSource::Message(_) => "msg",
        OriginSource::Api => "api",
        OriginSource::System => "sys",
    }
}

fn timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::from_secs(0))
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_session() {
        let mut mgr = SessionManager::new();
        let id = SessionId("cli_test".into());
        let session = mgr.get_or_create(&id, &OriginSource::Cli);
        assert_eq!(session.state, SessionState::Active);
        assert_eq!(session.origin_source, OriginSource::Cli);
    }

    #[test]
    fn test_get_or_create_reuses_existing() {
        let mut mgr = SessionManager::new();
        let id = SessionId("test".into());
        mgr.get_or_create(&id, &OriginSource::Cli);
        // Same id should return existing session
        let session = mgr.get_or_create(&id, &OriginSource::Ui);
        assert_eq!(session.origin_source, OriginSource::Cli);
    }

    #[test]
    fn test_close_session() {
        let mut mgr = SessionManager::new();
        let id = SessionId("test".into());
        mgr.get_or_create(&id, &OriginSource::Cli);
        mgr.close_session(&id);
        assert_eq!(mgr.get(&id).unwrap().state, SessionState::Closed);
    }

    #[test]
    fn test_remove_session() {
        let mut mgr = SessionManager::new();
        let id = SessionId("test".into());
        mgr.get_or_create(&id, &OriginSource::Cli);
        mgr.remove_session(&id);
        assert!(mgr.get(&id).is_none());
    }

    #[test]
    fn test_active_count() {
        let mut mgr = SessionManager::new();
        mgr.get_or_create(&SessionId("a".into()), &OriginSource::Cli);
        mgr.get_or_create(&SessionId("b".into()), &OriginSource::Ui);
        assert_eq!(mgr.active_count(), 2);
        mgr.close_session(&SessionId("a".into()));
        assert_eq!(mgr.active_count(), 1);
    }

    #[test]
    fn test_generate_id() {
        let id = SessionManager::generate_id(&OriginSource::Cli, "user1");
        assert_eq!(id.0, "cli_user1");
        let id = SessionManager::generate_id(&OriginSource::Api, "req_123");
        assert_eq!(id.0, "api_req_123");
    }

    #[test]
    fn test_mark_idle_sessions() {
        let mut mgr = SessionManager::new().with_idle_timeout(0);
        mgr.get_or_create(&SessionId("test".into()), &OriginSource::Cli);
        mgr.mark_idle_sessions();
        assert_eq!(mgr.get(&SessionId("test".into())).unwrap().state, SessionState::Idle);
    }

    #[test]
    fn test_session_touch_updates_timestamp() {
        let mut mgr = SessionManager::new();
        let id = SessionId("test".into());
        mgr.get_or_create(&id, &OriginSource::Cli);
        let created = mgr.get(&id).unwrap().created_at;
        mgr.get_or_create(&id, &OriginSource::Cli);
        assert!(mgr.get(&id).unwrap().last_active_at >= created);
    }
}
