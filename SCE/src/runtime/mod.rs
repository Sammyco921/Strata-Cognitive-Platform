//! # Phase K — OS Integration Layer
//!
//! Transforms Strata from a deterministic execution engine into a continuously
//! running OS-level task execution runtime.
//!
//! ## Flow
//!
//! ```text
//! External Input (CLI/UI/Message/API)
//!   → RuntimeEvent
//!   → EventBus (ordered FIFO queue)
//!   → IntentAdapter (pure ControlIntent mapping)
//!   → ControlLayer::execute()
//!   → ResultRouter (route back to origin channel)
//!   → External Response
//! ```

pub mod adapters;
pub mod daemon;
pub mod event_bus;
pub mod intent_adapter;
pub mod observability;
pub mod result_router;
pub mod service;
pub mod session_manager;

use std::fmt;

/// A unique identifier for a user session.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The source origin of a runtime event.
#[derive(Debug, Clone, PartialEq)]
pub enum OriginSource {
    Cli,
    Ui,
    Message(String),
    Api,
    System,
}

/// External events that enter the runtime system.
///
/// All external inputs are normalized into this enum
/// before entering the EventBus.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeEvent {
    /// Raw CLI command string.
    CliCommand { user_id: String, input: String, session: SessionId },
    /// UI action with optional parameters.
    UiAction {
        user_id: String,
        action: String,
        params: Vec<(String, String)>,
        session: SessionId,
    },
    /// Message from an external messaging platform.
    MessageInput {
        user_id: String,
        source: String,
        text: String,
        session: SessionId,
    },
    /// API request with method and path.
    ApiRequest {
        user_id: String,
        method: String,
        path: String,
        body: String,
        session: SessionId,
    },
    /// Internal system signal.
    SystemSignal(SystemSignal),
}

impl RuntimeEvent {
    /// Create a CLI command event with identity context.
    pub fn cli_command(user_id: impl Into<String>, input: impl Into<String>, session: SessionId) -> Self {
        RuntimeEvent::CliCommand { user_id: user_id.into(), input: input.into(), session }
    }

    /// Create a UI action event with identity context.
    pub fn ui_action(user_id: impl Into<String>, action: impl Into<String>, params: Vec<(String, String)>, session: SessionId) -> Self {
        RuntimeEvent::UiAction { user_id: user_id.into(), action: action.into(), params, session }
    }

    /// Create a message input event with identity context.
    pub fn message_input(user_id: impl Into<String>, source: impl Into<String>, text: impl Into<String>, session: SessionId) -> Self {
        RuntimeEvent::MessageInput { user_id: user_id.into(), source: source.into(), text: text.into(), session }
    }

    /// Create an API request event with identity context.
    pub fn api_request(user_id: impl Into<String>, method: impl Into<String>, path: impl Into<String>, body: impl Into<String>, session: SessionId) -> Self {
        RuntimeEvent::ApiRequest { user_id: user_id.into(), method: method.into(), path: path.into(), body: body.into(), session }
    }

    /// Create a system signal event.
    pub fn system_signal(signal: SystemSignal) -> Self {
        RuntimeEvent::SystemSignal(signal)
    }

    /// Get the user_id from any variant (empty string for SystemSignal).
    pub fn user_id(&self) -> &str {
        match self {
            RuntimeEvent::CliCommand { user_id, .. } => user_id,
            RuntimeEvent::UiAction { user_id, .. } => user_id,
            RuntimeEvent::MessageInput { user_id, .. } => user_id,
            RuntimeEvent::ApiRequest { user_id, .. } => user_id,
            RuntimeEvent::SystemSignal(_) => "",
        }
    }

    /// Get the session from any variant that has one.
    pub fn session(&self) -> Option<&SessionId> {
        match self {
            RuntimeEvent::CliCommand { session, .. } => Some(session),
            RuntimeEvent::UiAction { session, .. } => Some(session),
            RuntimeEvent::MessageInput { session, .. } => Some(session),
            RuntimeEvent::ApiRequest { session, .. } => Some(session),
            RuntimeEvent::SystemSignal(_) => None,
        }
    }
}

/// Internal system signals for daemon lifecycle management.
#[derive(Debug, Clone, PartialEq)]
pub enum SystemSignal {
    Shutdown,
    Reload,
    Heartbeat,
    Gc,
}

/// Response sent back to the origin channel after execution.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeResponse {
    Success {
        output: String,
        event_ids: Vec<String>,
    },
    Denied {
        reason: String,
    },
    Error {
        message: String,
    },
    /// No response needed (e.g., heartbeat).
    Noop,
}

impl RuntimeResponse {
    pub fn success(output: impl Into<String>) -> Self {
        RuntimeResponse::Success {
            output: output.into(),
            event_ids: vec![],
        }
    }

    pub fn denied(reason: impl Into<String>) -> Self {
        RuntimeResponse::Denied {
            reason: reason.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        RuntimeResponse::Error {
            message: message.into(),
        }
    }
}
