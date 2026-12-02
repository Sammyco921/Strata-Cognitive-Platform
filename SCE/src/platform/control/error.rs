//! Canonical error taxonomy for kernel execution layers.
//!
//! Replaces all string-based error returns in ControlLayer,
//! CapabilityGraph, PermissionManager, ControlPipeline, and ToolExecutor.
//!
//! Every error is typed, has an ErrorCategory, and produces a ControlEvent.
//! No raw string errors may escape subsystem boundaries.
//!
//! See Phase 1.5 Operational Contract Layer Spec — Section 4.
//! See Phase B Spec — Section 3 (Error Model Normalization).

use crate::platform::control::permission::PermissionTier;

/// Error category — broad classification for all subsystem errors.
///
/// Every error MUST map into exactly one of these categories
/// before leaving its module boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorCategory {
    /// Invalid input, bad request, malformed intent.
    ValidationError,
    /// Capability not found, tool not registered, graph mismatch.
    CapabilityError,
    /// Permission denied, no delegate, insufficient tier.
    PermissionError,
    /// Tool execution failure, OS error, subprocess failure.
    ExecutionError,
    /// System invariant violation, bypass detected.
    SystemError,
    /// External tool or provider error.
    ExternalToolError,
    /// Serialization or deserialization failure.
    SerializationError,
    /// Unclassified — should not occur after full migration.
    UnknownError,
}

/// Canonical error taxonomy for all kernel execution layers.
///
/// Every error is typed, classifiable, and generates a ControlEvent.
/// String-based error returns are forbidden in kernel execution layers.
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionError {
    // Phase 0 — Composite
    CompositeFlattening {
        reason: String,
    },

    // Phase 1 — Capability Match
    CapabilityNotRegistered {
        intent: String,
    },
    CapabilityToolNotRegistered {
        capability_id: String,
        tool_name: String,
    },

    // Phase 2 — Permission
    PermissionDenied {
        reason: String,
    },
    PermissionNoDelegate {
        required: PermissionTier,
    },

    // Phase 3 — Dispatch
    ToolExecutionFailed {
        tool_name: String,
        details: String,
    },
    UnknownTool {
        tool_name: String,
    },

    // Phase 4 — Event Commit (infrastructure only, never business logic)
    EventCommitFailed {
        reason: String,
    },

    // Phase D — Task Graph
    TaskGraphError {
        reason: String,
    },
    TaskGraphExecutionError {
        reason: String,
    },

    // System-level
    InvariantViolation {
        rule: String,
        details: String,
    },
    BypassDetected {
        path: String,
    },
}

impl ExecutionError {
    /// Classify an error into a broad category.
    pub fn classification(&self) -> ErrorClassification {
        match self {
            ExecutionError::CompositeFlattening { .. }
            | ExecutionError::CapabilityNotRegistered { .. }
            | ExecutionError::CapabilityToolNotRegistered { .. } => {
                ErrorClassification::InputInvalid
            }
            ExecutionError::PermissionDenied { .. }
            | ExecutionError::PermissionNoDelegate { .. } => {
                ErrorClassification::Permission
            }
            ExecutionError::TaskGraphError { .. }
            | ExecutionError::TaskGraphExecutionError { .. } => {
                ErrorClassification::InputInvalid
            }
            ExecutionError::ToolExecutionFailed { .. }
            | ExecutionError::UnknownTool { .. }
            | ExecutionError::EventCommitFailed { .. } => {
                ErrorClassification::Infrastructure
            }
            ExecutionError::InvariantViolation { .. }
            | ExecutionError::BypassDetected { .. } => {
                ErrorClassification::System
            }
        }
    }

    /// Map to the Phase B spec ErrorCategory.
    pub fn category(&self) -> ErrorCategory {
        match self {
            ExecutionError::CompositeFlattening { .. } => ErrorCategory::ValidationError,
            ExecutionError::CapabilityNotRegistered { .. }
            | ExecutionError::CapabilityToolNotRegistered { .. } => {
                ErrorCategory::CapabilityError
            }
            ExecutionError::PermissionDenied { .. }
            | ExecutionError::PermissionNoDelegate { .. } => {
                ErrorCategory::PermissionError
            }
            ExecutionError::TaskGraphError { .. } => ErrorCategory::ValidationError,
            ExecutionError::TaskGraphExecutionError { .. } => ErrorCategory::ExecutionError,
            ExecutionError::ToolExecutionFailed { .. }
            | ExecutionError::UnknownTool { .. } => ErrorCategory::ExecutionError,
            ExecutionError::EventCommitFailed { .. } => ErrorCategory::SystemError,
            ExecutionError::InvariantViolation { .. }
            | ExecutionError::BypassDetected { .. } => ErrorCategory::SystemError,
        }
    }

    /// Human-readable message for this error.
    pub fn to_message(&self) -> String {
        match self {
            ExecutionError::CompositeFlattening { reason } => {
                format!("composite flattening failed: {}", reason)
            }
            ExecutionError::CapabilityNotRegistered { intent } => {
                format!("capability not registered for intent: {}", intent)
            }
            ExecutionError::CapabilityToolNotRegistered {
                capability_id,
                tool_name,
            } => {
                format!(
                    "capability '{}' references unregistered tool '{}'",
                    capability_id, tool_name
                )
            }
            ExecutionError::PermissionDenied { reason } => {
                format!("permission denied: {}", reason)
            }
            ExecutionError::PermissionNoDelegate { required } => {
                format!("no permission delegate for tier: {:?}", required)
            }
            ExecutionError::ToolExecutionFailed { tool_name, details } => {
                format!("tool '{}' execution failed: {}", tool_name, details)
            }
            ExecutionError::UnknownTool { tool_name } => {
                format!("unknown tool: {}", tool_name)
            }
            ExecutionError::TaskGraphError { reason } => {
                format!("task graph error: {}", reason)
            }
            ExecutionError::TaskGraphExecutionError { reason } => {
                format!("task graph execution failed: {}", reason)
            }
            ExecutionError::EventCommitFailed { reason } => {
                format!("event commit failed: {}", reason)
            }
            ExecutionError::InvariantViolation { rule, details } => {
                format!("invariant violation [{}]: {}", rule, details)
            }
            ExecutionError::BypassDetected { path } => {
                format!("bypass detected at: {}", path)
            }
        }
    }
}

/// Broad classification of an execution error.
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorClassification {
    /// Bad intent, unrecognized capability.
    InputInvalid,
    /// Denied by permission policy.
    Permission,
    /// Tool execution failure (OS error, subprocess failure).
    Infrastructure,
    /// Invariant violation, bypass detection, internal inconsistency.
    System,
}
