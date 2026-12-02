//! Transport-agnostic request/response schemas.
//!
//! These schemas define the wire format for companion clients
//! (Desktop Companion, Mobile Companion, Remote Execution).
//!
//! ## Companion Lifecycle
//!
//! Desktop Companion:
//!   ControlRequest → [permission check] → ControlResponse (completed/denied)
//!                                          → PermissionHandshake → PermissionDecision
//!
//! Mobile Companion:
//!   ControlRequest → ControlResponse (status update)
//!   PermissionHandshake → approve/deny → ControlResponse (completed)
//!
//! NO client implementations — only schema definitions.

use crate::platform::control::event::ControlEvent;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::ControlResult;
use crate::platform::control::ControlSource;

/// Companion client type.
#[derive(Debug, Clone, PartialEq)]
pub enum CompanionType {
    Desktop,
    Mobile,
    Cli,
    Web,
}

/// Request metadata from companion clients.
#[derive(Debug, Clone)]
pub struct RequestMetadata {
    pub client_version: String,
    pub session_id: Option<String>,
    pub timestamp_sequence: u64,
}

/// A control request from any companion client.
///
/// Transport-agnostic — serialized over HTTP, WebSocket, IPC, etc.
#[derive(Debug, Clone)]
pub struct ControlRequest {
    /// Client-assigned request ID for idempotency.
    pub request_id: String,
    /// Companion client source.
    pub source: ControlSource,
    /// The structured intent to execute.
    pub intent: ControlIntent,
    /// Client identifier (e.g. "desktop_companion", "cli").
    pub client_id: String,
    /// Optional session token for authenticated requests.
    pub session_token: Option<String>,
    /// Request metadata.
    pub metadata: RequestMetadata,
}

/// Lifecycle status of a control request.
#[derive(Debug, Clone)]
pub enum RequestStatus {
    /// Request accepted and queued for processing.
    Accepted,
    /// Permission required before execution can proceed.
    PendingPermission,
    /// Request rejected (permission denied or intent not recognized).
    Rejected,
    /// Request completed successfully.
    Completed,
}

/// A control response to any companion client.
#[derive(Debug, Clone)]
pub struct ControlResponse {
    /// Echo of the client request ID.
    pub request_id: String,
    /// Current lifecycle status.
    pub status: RequestStatus,
    /// The result of execution (set when status is Completed).
    pub result: Option<ControlResult>,
    /// Relevant control events (execution trace).
    pub events: Vec<ControlEvent>,
    /// If permission is required, this field is set.
    pub permission_required: Option<PermissionHandshake>,
}

/// Permission handshake model.
///
/// When a control action requires UserConfirmed or SystemCritical permission,
/// the pipeline responds with a PermissionHandshake instead of executing.
/// The client must present this to the user and respond with a PermissionDecision.
#[derive(Debug, Clone)]
pub struct PermissionHandshake {
    /// Unique handshake ID (matches a pending permission request).
    pub handshake_id: String,
    /// Human-readable description of what permission is requested.
    pub description: String,
    /// The resource or action being requested.
    pub resource: String,
    /// Required tier.
    pub required_tier: String,
    /// Available options for the client to present.
    pub options: Vec<PermissionOption>,
    /// The capability that requires this permission.
    pub capability_id: Option<String>,
}

/// A choice the user can make for a permission request.
#[derive(Debug, Clone)]
pub struct PermissionOption {
    pub label: String,
    pub action: PermissionDecisionAction,
    pub duration: Option<String>,
}

/// The decision made by the user for a permission request.
#[derive(Debug, Clone)]
pub enum PermissionDecisionAction {
    GrantOnce,
    GrantForSession,
    GrantAlways { resource_pattern: String },
    Deny,
    DenyAlways { resource_pattern: String },
}

/// The user's decision sent back to the pipeline.
#[derive(Debug, Clone)]
pub struct PermissionDecision {
    pub handshake_id: String,
    pub action: PermissionDecisionAction,
}

/// Envelope for transport — wraps all message types.
#[derive(Debug, Clone)]
pub enum ControlMessage {
    Request(ControlRequest),
    Response(ControlResponse),
    PermissionRequest(PermissionHandshake),
    PermissionDecision(PermissionDecision),
    Error {
        code: String,
        message: String,
    },
}

/// Build a ControlRequest from a raw intent and source.
///
/// Pure function — no state access, no side effects.
pub fn build_request(
    request_id: impl Into<String>,
    source: ControlSource,
    intent: ControlIntent,
    client_id: impl Into<String>,
    sequence: u64,
) -> ControlRequest {
    ControlRequest {
        request_id: request_id.into(),
        source,
        intent,
        client_id: client_id.into(),
        session_token: None,
        metadata: RequestMetadata {
            client_version: env!("CARGO_PKG_VERSION").to_string(),
            session_id: None,
            timestamp_sequence: sequence,
        },
    }
}
