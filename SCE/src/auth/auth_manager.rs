use std::collections::HashMap;

use crate::auth::auth_session::{
    generate_session_id, AuthSession, DeviceInfo, default_session_duration_secs,
};
use crate::auth::error::IdentityError;
use crate::auth::token::{generate_token, Token};
use crate::auth::user_identity::{UserIdentity, UserRole};

#[derive(Debug)]
pub struct AuthManager {
    users: HashMap<String, UserIdentity>,
    sessions: HashMap<String, AuthSession>,
    tokens: HashMap<String, Token>,
    sequence_counter: u64,
}

impl AuthManager {
    pub fn new() -> Self {
        AuthManager {
            users: HashMap::new(),
            sessions: HashMap::new(),
            tokens: HashMap::new(),
            sequence_counter: 0,
        }
    }

    pub fn register_user(
        &mut self,
        display_name: &str,
        email: Option<&str>,
        role: UserRole,
    ) -> UserIdentity {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;
        let user_id = format!("u_{}_{}", display_name.to_lowercase(), seq);

        let user = UserIdentity::new(
            user_id.clone(),
            display_name.to_string(),
            email.map(|e| e.to_string()),
            role,
            seq,
        );

        self.users.insert(user_id.clone(), user.clone());
        user
    }

    pub fn login(
        &mut self,
        user_id: &str,
        device_info: DeviceInfo,
    ) -> Result<(AuthSession, Token), IdentityError> {
        let user = self
            .users
            .get(user_id)
            .ok_or_else(|| IdentityError::InvalidCredentials("user not found".to_string()))?;

        let seq = self.sequence_counter;
        self.sequence_counter += 1;
        let session_id = generate_session_id(user_id, seq);
        let issued_at = seq;
        let expires_at = issued_at + default_session_duration_secs();

        let session = AuthSession {
            session_id: session_id.clone(),
            user_id: user.user_id.clone(),
            created_at: issued_at,
            expires_at,
            active: true,
            device_info,
        };

        let token = generate_token(user_id, &session_id, issued_at, expires_at);

        self.tokens
            .insert(token.token_id.clone(), token.clone());
        self.sessions
            .insert(session_id.clone(), session.clone());

        Ok((session, token))
    }

    pub fn validate_session(&self, session_id: &str, current_time: u64) -> Option<&AuthSession> {
        let session = self.sessions.get(session_id)?;
        if !session.active || session.is_expired(current_time) {
            return None;
        }
        Some(session)
    }

    /// Strict validation: session must be valid AND belong to the specified user.
    /// Returns Ok(session) or IdentityError with specific reason.
    pub fn validate_session_for_user(
        &self,
        session_id: &str,
        user_id: &str,
        current_time: u64,
    ) -> Result<&AuthSession, IdentityError> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| IdentityError::SessionNotFound("session not found".into()))?;

        if !session.active {
            return Err(IdentityError::SessionExpired("session has been revoked".into()));
        }

        if session.is_expired(current_time) {
            return Err(IdentityError::SessionExpired("session has expired".into()));
        }

        if session.user_id != user_id {
            return Err(IdentityError::UnauthorizedAccess(
                "session does not belong to this user".into(),
            ));
        }

        Ok(session)
    }

    /// Create a session for a user, auto-registering them if they don't exist.
    ///
    /// Returns the session_id string. This is the primary login method for the GUI.
    /// Users are created with default UserRole::Member if not already registered.
    pub fn create_session(&mut self, user_id: &str, current_time: u64) -> String {
        if !self.users.contains_key(user_id) {
            self.register_user(user_id, None, crate::auth::user_identity::UserRole::User);
        }

        let seq = self.sequence_counter;
        self.sequence_counter += 1;
        let session_id = generate_session_id(user_id, seq);
        let expires_at = current_time + default_session_duration_secs();

        let session = AuthSession {
            session_id: session_id.clone(),
            user_id: user_id.to_string(),
            created_at: current_time,
            expires_at,
            active: true,
            device_info: DeviceInfo {
                device_id: "strata-gui".into(),
                platform: std::env::consts::OS.into(),
                app_version: "0.1.0".into(),
            },
        };

        self.sessions.insert(session_id.clone(), session);
        session_id
    }

    /// Register a session with a specific session_id (e.g., for chat sessions).
    ///
    /// Does NOT create a token. Used by RuntimeBridge to register chat
    /// sessions (like "ui_chat_0") in AuthManager so they pass the auth gate.
    pub fn register_chat_session(&mut self, session_id: &str, user_id: &str, current_time: u64) {
        let expires_at = current_time + default_session_duration_secs();
        let session = AuthSession {
            session_id: session_id.to_string(),
            user_id: user_id.to_string(),
            created_at: current_time,
            expires_at,
            active: true,
            device_info: DeviceInfo::local(),
        };
        self.sessions.insert(session_id.to_string(), session);
    }

    pub fn revoke_session(&mut self, session_id: &str) {
        if let Some(session) = self.sessions.get_mut(session_id) {
            session.active = false;
        }
        self.tokens.retain(|_, t| t.session_id != session_id);
    }

    pub fn validate_token(&self, token: &Token, current_time: u64) -> Result<&AuthSession, IdentityError> {
        if current_time > token.expires_at {
            return Err(IdentityError::SessionExpired(
                "token has expired".to_string(),
            ));
        }

        let expected_sig = crate::auth::token::hash_token(&token.token_id, &token.user_id, &token.session_id);
        if token.signature != expected_sig {
            return Err(IdentityError::InvalidCredentials(
                "token signature mismatch".to_string(),
            ));
        }

        let session = self.sessions.get(&token.session_id).ok_or_else(|| {
            IdentityError::SessionNotFound("session not found".to_string())
        })?;

        if !session.active || current_time > session.expires_at {
            return Err(IdentityError::SessionExpired(
                "session is no longer active".to_string(),
            ));
        }

        Ok(session)
    }

    pub fn get_user(&self, user_id: &str) -> Option<&UserIdentity> {
        self.users.get(user_id)
    }

    pub fn get_session(&self, session_id: &str) -> Option<&AuthSession> {
        self.sessions.get(session_id)
    }

    pub fn list_users(&self) -> Vec<&UserIdentity> {
        self.users.values().collect()
    }

    pub fn list_active_sessions(&self) -> Vec<&AuthSession> {
        self.sessions
            .values()
            .filter(|s| s.active)
            .collect()
    }

    pub fn user_count(&self) -> usize {
        self.users.len()
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn token_count(&self) -> usize {
        self.tokens.len()
    }
}

impl Default for AuthManager {
    fn default() -> Self {
        Self::new()
    }
}
