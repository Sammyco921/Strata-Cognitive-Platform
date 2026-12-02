use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum IdentityError {
    InvalidCredentials(String),
    SessionExpired(String),
    SessionNotFound(String),
    UnauthorizedAccess(String),
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentityError::InvalidCredentials(msg) => write!(f, "Invalid credentials: {}", msg),
            IdentityError::SessionExpired(msg) => write!(f, "Session expired: {}", msg),
            IdentityError::SessionNotFound(msg) => write!(f, "Session not found: {}", msg),
            IdentityError::UnauthorizedAccess(msg) => write!(f, "Unauthorized: {}", msg),
        }
    }
}
