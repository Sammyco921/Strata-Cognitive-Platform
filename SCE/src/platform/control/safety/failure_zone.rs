//! # FailureZone — Phase J3
//!
//! Isolate failures so they cannot corrupt execution pipeline or event integrity.
//!
//! ## Behavior
//!
//! - Every tool failure is captured into a FailureZone
//! - FailureZone is appended AFTER execution completes
//! - FailureZone does NOT interrupt pipeline flow unless fatal kernel error occurs
//! - No failure ever directly mutates ControlEventStream outside final commit stage

use crate::platform::control::error::ExecutionError;

/// Severity classification for a failure.
#[derive(Debug, Clone, PartialEq)]
pub enum FailureSeverity {
    /// Temporary failure that may succeed on retry (e.g. file busy).
    Transient,
    /// Failure that can be recovered by user intervention (e.g. disk full).
    Recoverable,
    /// Non-recoverable kernel or invariant violation.
    Fatal,
}

/// An isolated failure capture.
///
/// Created after execution completes. Does NOT interrupt pipeline flow
/// unless severity is Fatal.
#[derive(Debug, Clone)]
pub struct FailureZone {
    /// Unique identifier for this zone.
    pub zone_id: String,
    /// Event IDs associated with this failure.
    pub isolated_events: Vec<String>,
    /// Severity classification.
    pub severity: FailureSeverity,
    /// The underlying execution error.
    pub error: ExecutionError,
}

/// Capture a tool failure into a FailureZone.
///
/// The zone is created AFTER execution completes. It carries the error,
/// severity classification, and associated event IDs.
pub fn capture_failure(
    zone_id: &str,
    event_id: &str,
    error: &ExecutionError,
) -> FailureZone {
    let severity = classify_severity(error);

    FailureZone {
        zone_id: zone_id.to_string(),
        isolated_events: vec![event_id.to_string()],
        severity,
        error: error.clone(),
    }
}

/// Capture a failure with multiple associated event IDs.
pub fn capture_failure_with_events(
    zone_id: &str,
    event_ids: &[String],
    error: &ExecutionError,
) -> FailureZone {
    let severity = classify_severity(error);

    FailureZone {
        zone_id: zone_id.to_string(),
        isolated_events: event_ids.to_vec(),
        severity,
        error: error.clone(),
    }
}

/// Classify the severity of an execution error.
fn classify_severity(error: &ExecutionError) -> FailureSeverity {
    match error {
        // Tool execution failures may be transient
        ExecutionError::ToolExecutionFailed { .. } => FailureSeverity::Transient,
        // Permission issues are recoverable (user can grant)
        ExecutionError::PermissionDenied { .. }
        | ExecutionError::PermissionNoDelegate { .. } => FailureSeverity::Recoverable,
        // Task graph errors may be transient or recoverable
        ExecutionError::TaskGraphError { .. }
        | ExecutionError::TaskGraphExecutionError { .. } => FailureSeverity::Transient,
        // Composite flattening is transient
        ExecutionError::CompositeFlattening { .. } => FailureSeverity::Transient,
        // Invariant violations and bypasses are fatal
        ExecutionError::InvariantViolation { .. }
        | ExecutionError::BypassDetected { .. } => FailureSeverity::Fatal,
        // Missing registration is recoverable (configuration issue)
        ExecutionError::CapabilityNotRegistered { .. }
        | ExecutionError::CapabilityToolNotRegistered { .. } => FailureSeverity::Recoverable,
        // Unknown tool is a configuration issue
        ExecutionError::UnknownTool { .. } => FailureSeverity::Recoverable,
        // Event commit failure is fatal
        ExecutionError::EventCommitFailed { .. } => FailureSeverity::Fatal,
    }
}

/// Check whether a failure zone indicates a fatal error.
pub fn is_fatal(zone: &FailureZone) -> bool {
    zone.severity == FailureSeverity::Fatal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capture_tool_failure_transient() {
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "read_file".into(),
            details: "file not found".into(),
        };
        let zone = capture_failure("zone_1", "event_1", &error);
        assert_eq!(zone.zone_id, "zone_1");
        assert_eq!(zone.isolated_events, vec!["event_1"]);
        assert_eq!(zone.severity, FailureSeverity::Transient);
        assert!(!is_fatal(&zone));
    }

    #[test]
    fn test_capture_permission_denied_recoverable() {
        let error = ExecutionError::PermissionDenied {
            reason: "not granted".into(),
        };
        let zone = capture_failure("zone_2", "event_2", &error);
        assert_eq!(zone.severity, FailureSeverity::Recoverable);
    }

    #[test]
    fn test_capture_invariant_violation_fatal() {
        let error = ExecutionError::InvariantViolation {
            rule: "test".into(),
            details: "invariant broken".into(),
        };
        let zone = capture_failure("zone_3", "event_3", &error);
        assert_eq!(zone.severity, FailureSeverity::Fatal);
        assert!(is_fatal(&zone));
    }

    #[test]
    fn test_capture_bypass_detected_fatal() {
        let error = ExecutionError::BypassDetected {
            path: "direct_call".into(),
        };
        let zone = capture_failure("zone_4", "event_4", &error);
        assert_eq!(zone.severity, FailureSeverity::Fatal);
    }

    #[test]
    fn test_capture_unknown_tool_recoverable() {
        let error = ExecutionError::UnknownTool {
            tool_name: "nonexistent".into(),
        };
        let zone = capture_failure("zone_5", "event_5", &error);
        assert_eq!(zone.severity, FailureSeverity::Recoverable);
    }

    #[test]
    fn test_capture_event_commit_failure_fatal() {
        let error = ExecutionError::EventCommitFailed {
            reason: "storage full".into(),
        };
        let zone = capture_failure("zone_6", "event_6", &error);
        assert_eq!(zone.severity, FailureSeverity::Fatal);
    }

    #[test]
    fn test_capture_task_graph_error_transient() {
        let error = ExecutionError::TaskGraphError {
            reason: "cycle detected".into(),
        };
        let zone = capture_failure("zone_7", "event_7", &error);
        assert_eq!(zone.severity, FailureSeverity::Transient);
    }

    #[test]
    fn test_capture_with_multiple_events() {
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "fail".into(),
        };
        let zone = capture_failure_with_events(
            "zone_8",
            &["event_a".into(), "event_b".into()],
            &error,
        );
        assert_eq!(zone.isolated_events.len(), 2);
    }

    #[test]
    fn test_deterministic_severity() {
        let err1 = ExecutionError::ToolExecutionFailed {
            tool_name: "a".into(),
            details: "fail".into(),
        };
        let err2 = ExecutionError::ToolExecutionFailed {
            tool_name: "b".into(),
            details: "fail".into(),
        };
        let z1 = capture_failure("z1", "e1", &err1);
        let z2 = capture_failure("z2", "e2", &err2);
        assert_eq!(z1.severity, z2.severity);
    }
}
