//! Execution mode tagging.
//!
//! Every execution request carries an explicit mode tag.
//! No request is allowed to be unclassified.
//!
//! See Phase 1.5 Operational Contract Layer Spec — Section 1.

use crate::platform::control::intent::ControlIntent;
use crate::platform::control::ControlSource;

/// Execution mode — every request carries one. No unclassified requests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExecutionMode {
    /// Legacy path — bypasses temporarily permitted.
    /// All tool calls are logged to ControlEventStream.
    /// Emits deprecation warning on every invocation.
    Legacy,

    /// Controlled path — full pipeline enforced.
    /// All dispatch through ControlLayer.
    /// Violations are treated as system invariant failures.
    Controlled,
}

/// A classified execution request carrying an explicit execution mode.
#[derive(Debug, Clone)]
pub struct ExecutionRequest {
    pub intent: ControlIntent,
    pub source: ControlSource,
    pub mode: ExecutionMode,
    /// D6 external origin node ID, if the request originated from a remote peer.
    /// `None` for local requests.
    pub origin_node_id: Option<String>,
}
