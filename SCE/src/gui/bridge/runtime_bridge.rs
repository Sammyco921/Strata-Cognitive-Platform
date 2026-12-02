//! # Phase M2 — Runtime Bridge (Core)
//!
//! Connects GUI input to the runtime execution pipeline and returns results.
//!
//! ## Flow
//!
//! ```text
//! send_user_message(text, chat_id)
//!   → SessionBridge::resolve(chat_id) → SessionId
//!   → RuntimeEvent::MessageInput { source: "gui", text, session }
//!   → StrataDaemon::handle_runtime_event(event) → RuntimeResponse
//!   → ResponseStream::push(session_id, response)
//!   → format_response(response) → String
//! ```
//!
//! ## Rules
//!
//! - Stateless except for session mapping
//! - No direct tool execution
//! - No runtime pipeline bypass
//! - All execution flows through daemon → ControlLayer

use std::fmt;

use crate::cognition::r#loop::CognitiveLoop;
use crate::cognition::system::types::CognitionSystemOutput;
use crate::config::StrataConfig;
use crate::gui::bridge::debug_trace::trace;
use crate::gui::bridge::response_stream::ResponseStream;
use crate::gui::bridge::session_bridge::SessionBridge;
use crate::gui::control_surface::control_surface_state::ExecutionPreview;
use crate::platform::control::event::ControlEvent;
use crate::platform::control::permission::PendingRequest;
use crate::platform::control::task_graph;
use crate::runtime::daemon::StrataDaemon;
use crate::runtime::intent_adapter::{convert_to_intent, IntentConversion};
use crate::runtime::result_router::format_response;
use crate::runtime::session_manager::SessionManager;
use crate::runtime::{OriginSource, RuntimeEvent};

/// The bridge between the desktop GUI and the runtime daemon.
///
/// Owns the daemon instance and all bridge sub-components.
/// Provides a clean synchronous API for the GUI to send messages.
pub struct RuntimeBridge {
    daemon: StrataDaemon,
    session_bridge: SessionBridge,
    response_stream: ResponseStream,
    user_id: String,
    auth_error: Option<String>,
    cognitive_loop: Option<CognitiveLoop>,
}

impl RuntimeBridge {
    /// Create a new bridge that owns the given daemon.
    pub fn new(daemon: StrataDaemon) -> Self {
        RuntimeBridge {
            daemon,
            session_bridge: SessionBridge::new(),
            response_stream: ResponseStream::new(),
            user_id: "default_user".into(),
            auth_error: None,
            cognitive_loop: None,
        }
    }

    pub fn with_cognitive_loop(daemon: StrataDaemon, config: StrataConfig) -> Self {
        let storage_path = config.storage_path.clone();
        let _ = std::fs::create_dir_all(&storage_path);
        let storage = Box::new(crate::storage::FileStorage::new(storage_path));
        let loop_ = CognitiveLoop::new(config, Some(storage));
        RuntimeBridge {
            daemon,
            session_bridge: SessionBridge::new(),
            response_stream: ResponseStream::new(),
            user_id: "default_user".into(),
            auth_error: None,
            cognitive_loop: Some(loop_),
        }
    }

    pub fn send_user_message_with_trace(&mut self, text: &str, chat_index: usize) -> (String, Option<CognitionSystemOutput>) {
        let response = self.send_user_message(text, chat_index);
        let trace_output = self.cognitive_loop.as_mut().map(|loop_| loop_.run_once(text));
        (response, trace_output)
    }

    pub fn cognitive_loop_mut(&mut self) -> Option<&mut CognitiveLoop> {
        self.cognitive_loop.as_mut()
    }

    pub fn has_cognitive_loop(&self) -> bool {
        self.cognitive_loop.is_some()
    }

    /// Set the active user for this bridge session.
    pub fn set_user(&mut self, user_id: impl Into<String>) {
        self.user_id = user_id.into();
    }

    /// Get the current user id.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    /// Send a user message through the runtime pipeline and return the response text.
    ///
    /// 1. Resolves chat_index → SessionId (creating if needed)
    /// 2. Creates RuntimeEvent::MessageInput
    /// 3. Passes through daemon's handle_runtime_event (full pipeline)
    /// 4. Formats RuntimeResponse into display text
    /// 5. Buffers response in ResponseStream for future polling
    pub fn send_user_message(&mut self, text: &str, chat_index: usize) -> String {
        trace(&format!("send_user_message: chat={} text=\"{}\"", chat_index, text));

        if !self.daemon.is_running() {
            trace("send_user_message: daemon not running, returning error");
            return "Strata couldn't complete that action. The system is not ready.".to_string();
        }

        let session_id = self.session_bridge.resolve(chat_index);
        trace(&format!("send_user_message: resolved session={:?}", session_id));

        if !self.daemon.is_running() {
            trace("send_user_message: daemon shut down during session resolution");
            return "Strata couldn't complete that action. The system is not ready.".to_string();
        }

        // Ensure session is registered with the daemon
        {
            let sm = self.daemon.session_manager();
            sm.get_or_create(&session_id, &OriginSource::Ui);
        }

        // Register the chat session in AuthManager if not already present.
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if self.daemon.auth_manager_ref().get_session(&session_id.0).is_none() {
                self.daemon.auth_manager().register_chat_session(&session_id.0, &self.user_id, now);
                trace(&format!("send_user_message: registered session {} for user {}", session_id.0, self.user_id));
            }
        }

        if self.user_id.is_empty() {
            trace("send_user_message: no user_id set");
            return "Strata couldn't complete that action. Please log in again.".to_string();
        }

        let event = RuntimeEvent::MessageInput {
            user_id: self.user_id.clone(),
            source: "gui".to_string(),
            text: text.to_string(),
            session: session_id.clone(),
        };

        trace("send_user_message: dispatching to daemon...");
        let response = self.daemon.handle_runtime_event(event);
        trace(&format!("send_user_message: daemon returned {:?}", response));

        self.response_stream.push(session_id.clone(), response.clone());

        let formatted = format_response(&response);
        trace(&format!("send_user_message: formatted response length={}", formatted.len()));
        formatted
    }

    /// Access the response stream for polling incremental results.
    pub fn response_stream(&mut self) -> &mut ResponseStream {
        &mut self.response_stream
    }

    /// Register a new chat session in the backend.
    ///
    /// 1. Resolves chat_index → SessionId (creating if needed)
    /// 2. Registers with SessionManager
    /// 3. Registers with AuthManager for the current user
    /// 4. Returns the SessionId string
    ///
    /// Call this at chat creation time so the session exists before
    /// any message is sent.
    pub fn register_chat(&mut self, chat_index: usize) -> String {
        let session_id = self.session_bridge.resolve(chat_index);
        trace(&format!("register_chat: chat={} session={:?}", chat_index, session_id));

        {
            let sm = self.daemon.session_manager();
            sm.get_or_create(&session_id, &OriginSource::Ui);
        }

        if !self.user_id.is_empty() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if self.daemon.auth_manager_ref().get_session(&session_id.0).is_none() {
                self.daemon.auth_manager().register_chat_session(&session_id.0, &self.user_id, now);
                trace(&format!("register_chat: registered session {} for user {}", session_id.0, self.user_id));
            }
        }

        session_id.0.clone()
    }

    /// Check if a chat session has been registered in the backend.
    pub fn chat_session_exists(&self, chat_index: usize) -> bool {
        let session_id = SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", chat_index));
        self.daemon.auth_manager_ref().get_session(&session_id.0).is_some()
    }

    /// Return the number of registered chat sessions.
    pub fn chat_count(&self) -> usize {
        self.session_bridge.len()
    }

    /// Access the session bridge for diagnostic information.
    pub fn session_bridge(&self) -> &SessionBridge {
        &self.session_bridge
    }

    /// Access the underlying daemon (e.g., for shutdown).
    pub fn daemon(&mut self) -> &mut StrataDaemon {
        &mut self.daemon
    }

    /// Get the current auth error, if any.
    pub fn auth_error(&self) -> Option<&String> {
        self.auth_error.as_ref()
    }

    /// Clear any stored auth error.
    pub fn clear_auth_error(&mut self) {
        self.auth_error = None;
    }

    /// Create a new session for the given user via AuthManager.
    ///
    /// Returns the session_id if successful, None if the user_id is invalid.
    /// Also sets this bridge's user_id to the given user.
    pub fn create_session(&mut self, user_id: &str) -> Option<String> {
        if user_id.trim().is_empty() {
            self.auth_error = Some("Username cannot be empty".to_string());
            return None;
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let session_id = self.daemon.auth_manager().create_session(user_id, now);
        self.user_id = user_id.to_string();
        self.auth_error = None;
        Some(session_id)
    }

    /// Logout: revoke the current session and reset bridge state.
    pub fn logout(&mut self) {
        let user_id = self.user_id.clone();
        if !user_id.is_empty() {
            // Revoke all sessions for this user via the daemon's auth manager.
            let sessions: Vec<String> = self.daemon.auth_manager_ref()
                .list_active_sessions()
                .iter()
                .filter(|s| s.user_id == user_id)
                .map(|s| s.session_id.clone())
                .collect();
            for sid in sessions {
                self.daemon.auth_manager().revoke_session(&sid);
            }
        }
        self.user_id.clear();
        self.auth_error = None;
    }

    /// Check if the daemon is still running.
    pub fn is_running(&self) -> bool {
        self.daemon.is_running()
    }

    /// Generate an execution preview for the given text without executing.
    pub fn preview_execution(&self, text: &str) -> Option<ExecutionPreview> {
        match convert_to_intent(&RuntimeEvent::MessageInput {
            user_id: self.user_id.clone(),
            source: "preview".into(),
            text: text.to_string(),
            session: crate::runtime::SessionId("preview".into()),
        }) {
            IntentConversion::Ready(intent) => {
                let cap = self.daemon.control().capability_graph().match_intent(&intent);
                let graph = task_graph::build_task_graph(&intent);
                let steps: Vec<String> = graph
                    .nodes
                    .iter()
                    .map(|n| format!("{:?}", n.intent))
                    .collect();
                let tier = cap
                    .as_ref()
                    .map(|n| n.required_permission.label().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                let risk_flags = risk_flags_for_tier(&tier);
                Some(ExecutionPreview {
                    intent: format!("{:?}", intent),
                    capability_match: cap.map(|n| n.id.clone()),
                    task_graph_summary: steps,
                    risk_flags,
                    estimated_steps: graph.nodes.len(),
                    permission_tier: tier,
                })
            }
            IntentConversion::Informational(msg) => Some(ExecutionPreview {
                intent: msg.clone(),
                capability_match: None,
                task_graph_summary: vec![],
                risk_flags: vec![],
                estimated_steps: 0,
                permission_tier: "informational".to_string(),
            }),
            IntentConversion::None(reason) => Some(ExecutionPreview {
                intent: format!("unrecognized: {}", reason),
                capability_match: None,
                task_graph_summary: vec![],
                risk_flags: vec!["unrecognized command".to_string()],
                estimated_steps: 0,
                permission_tier: "none".to_string(),
            }),
        }
    }

    /// Get pending permission requests from the daemon's control layer.
    pub fn get_pending_permissions(&self) -> Vec<PendingRequest> {
        self.daemon
            .control()
            .permission_manager()
            .list_pending()
            .into_iter()
            .cloned()
            .collect()
    }

    /// Get latest execution trace from the daemon.
    pub fn get_latest_execution_trace(&self, limit: usize) -> Vec<ControlEvent> {
        self.daemon.get_latest_execution_trace(limit)
    }

    /// Get buffered execution previews (currently empty; populated on send).
    pub fn get_execution_previews(&self) -> &[ExecutionPreview] {
        &[]
    }

    /// Approve a pending permission request.
    pub fn approve_permission(&mut self, request_id: &str) {
        self.daemon.control_mut().grant_permission(request_id);
    }

    /// Deny a pending permission request.
    pub fn deny_permission(&mut self, request_id: &str) {
        self.daemon.control_mut().deny_permission(request_id);
    }
}

fn risk_flags_for_tier(tier: &str) -> Vec<String> {
    match tier {
        "system_critical" => vec![
            "System-critical operation — requires elevated approval".to_string(),
            "May modify system configuration".to_string(),
        ],
        "user_confirmed" => vec![
            "Requires user confirmation — potentially destructive".to_string(),
        ],
        _ => vec![],
    }
}

impl fmt::Debug for RuntimeBridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeBridge")
            .field("session_bridge", &self.session_bridge)
            .field("response_stream", &self.response_stream)
            .field("daemon_running", &self.daemon.is_running())
            .field("has_cognitive_loop", &self.cognitive_loop.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::session_manager::SessionManager;
    use crate::runtime::RuntimeResponse;

    /// Create a session for a user in the bridge's daemon auth manager.
    fn setup_bridge_session(bridge: &mut RuntimeBridge, user_id: &str) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let sid = bridge.daemon().auth_manager().create_session(user_id, now);
        bridge.set_user(user_id);
        sid
    }

    #[test]
    fn test_send_message_returns_text() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        let result = bridge.send_user_message("help", 0);
        assert!(!result.is_empty());
        assert!(result.contains("Available commands") || result.contains("cpu"));
    }

    #[test]
    fn test_send_unknown_command_returns_error() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        let result = bridge.send_user_message("xyznonexistent12345", 0);
        assert!(result.contains("didn't understand") || result.contains("couldn't complete"));
    }

    #[test]
    fn test_same_chat_reuses_session() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        bridge.send_user_message("cpu", 0);
        bridge.send_user_message("memory", 0);

        let sm = bridge.daemon().session_manager();
        let expected_id = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
        let session = sm.get(&expected_id);
        assert!(session.is_some());
        assert_eq!(session.unwrap().origin_source, OriginSource::Ui);
    }

    #[test]
    fn test_different_chats_different_sessions() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        bridge.send_user_message("cpu", 0);
        bridge.send_user_message("memory", 1);

        let sm = bridge.daemon().session_manager();
        let id0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
        let id1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");

        assert!(sm.get(&id0).is_some());
        assert!(sm.get(&id1).is_some());
    }

    #[test]
    fn test_response_stream_contains_response() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        bridge.send_user_message("cpu", 0);

        let expected_id = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
        let response = bridge.response_stream().poll(&expected_id);

        assert!(response.is_some());
        match response.unwrap() {
            RuntimeResponse::Success { output, .. } => {
                assert!(!output.is_empty());
            }
            RuntimeResponse::Denied { .. } => {} // also acceptable
            other => panic!("expected Success or Denied, got {:?}", other),
        }
    }

    #[test]
    fn test_is_running_after_send() {
        let daemon = StrataDaemon::start();
        let mut bridge = RuntimeBridge::new(daemon);
        setup_bridge_session(&mut bridge, "test_user");

        assert!(bridge.is_running());
        bridge.send_user_message("help", 0);
        assert!(bridge.is_running());
    }
}
