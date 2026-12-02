use std::hash::{DefaultHasher, Hash, Hasher};

use crate::auth::auth_session::AuthSession;
use crate::auth::error::IdentityError;

#[derive(Debug, Clone)]
pub struct Token {
    pub token_id: String,
    pub user_id: String,
    pub session_id: String,
    pub issued_at: u64,
    pub expires_at: u64,
    pub signature: String,
}

pub fn hash_token(token_id: &str, user_id: &str, session_id: &str) -> String {
    let mut hasher = DefaultHasher::new();
    token_id.hash(&mut hasher);
    user_id.hash(&mut hasher);
    session_id.hash(&mut hasher);
    format!("tok_{:x}", hasher.finish())
}

fn generate_token_id(user_id: &str, session_id: &str, issued_at: u64) -> String {
    let mut hasher = DefaultHasher::new();
    user_id.hash(&mut hasher);
    session_id.hash(&mut hasher);
    issued_at.hash(&mut hasher);
    format!("tok_{:x}", hasher.finish())
}

pub fn generate_token(
    user_id: &str,
    session_id: &str,
    issued_at: u64,
    expires_at: u64,
) -> Token {
    let token_id = generate_token_id(user_id, session_id, issued_at);
    let signature = hash_token(&token_id, user_id, session_id);
    Token {
        token_id,
        user_id: user_id.to_string(),
        session_id: session_id.to_string(),
        issued_at,
        expires_at,
        signature,
    }
}

pub fn validate_token<'a>(
    token: &Token,
    current_time: u64,
    sessions: &'a [AuthSession],
) -> Result<&'a AuthSession, IdentityError> {
    if current_time > token.expires_at {
        return Err(IdentityError::SessionExpired(
            "token has expired".to_string(),
        ));
    }

    let expected_sig = hash_token(&token.token_id, &token.user_id, &token.session_id);
    if token.signature != expected_sig {
        return Err(IdentityError::InvalidCredentials(
            "token signature mismatch".to_string(),
        ));
    }

    let session = sessions
        .iter()
        .find(|s| s.session_id == token.session_id && s.user_id == token.user_id)
        .ok_or_else(|| IdentityError::SessionNotFound("session not found".to_string()))?;

    if !session.active || current_time > session.expires_at {
        return Err(IdentityError::SessionExpired(
            "session is no longer active".to_string(),
        ));
    }

    Ok(session)
}
