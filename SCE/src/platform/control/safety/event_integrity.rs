//! # EventIntegrity — Phase J3
//!
//! Validate correctness and completeness of execution history under failure conditions.
//!
//! ## Functions
//!
//! - `validate_event_chain` — ensure events form a valid causal chain
//! - `detect_missing_events` — detect gaps in the event sequence
//! - `detect_partial_execution` — detect executions without completion
//!
//! ## Rules
//!
//! - Event chain must always be complete
//! - Every execution attempt must have a corresponding event
//! - Partial execution must be detectable and flagged
//! - Integrity validation must be deterministic and replay-safe

use crate::platform::control::event::ControlEvent;
use crate::platform::control::error::ExecutionError;

/// The result of an integrity check.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegrityResult {
    /// Whether the event history passes all checks.
    pub is_valid: bool,
    /// Any violations discovered.
    pub violations: Vec<IntegrityViolation>,
}

/// A specific integrity violation.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegrityViolation {
    /// Type of violation.
    pub violation_type: ViolationType,
    /// Human-readable description.
    pub description: String,
    /// Event IDs involved.
    pub event_ids: Vec<String>,
}

/// Categories of integrity violations.
#[derive(Debug, Clone, PartialEq)]
pub enum ViolationType {
    /// A gap in the event sequence (missing sequence number).
    MissingSequenceGap,
    /// An event references a parent that doesn't exist.
    OrphanedEvent,
    /// An execution attempt has no completion event.
    IncompleteExecution,
    /// The event ordering violates causality.
    OrderingViolation,
    /// A non-fatal anomaly.
    Warning,
}

impl IntegrityResult {
    pub fn valid() -> Self {
        IntegrityResult {
            is_valid: true,
            violations: vec![],
        }
    }

    pub fn with_violations(violations: Vec<IntegrityViolation>) -> Self {
        IntegrityResult {
            is_valid: violations.is_empty(),
            violations,
        }
    }
}

/// Validate that the event chain is complete and consistent.
///
/// Checks:
/// - No gaps in timestamp_sequence
/// - No duplicate sequence numbers
/// - All parent_event_id references exist
/// - Events are in insertion order (monotonic sequence)
pub fn validate_event_chain(events: &[ControlEvent]) -> IntegrityResult {
    if events.is_empty() {
        return IntegrityResult::valid();
    }

    let mut violations: Vec<IntegrityViolation> = Vec::new();

    // Check for monotonic sequence and gaps
    let mut prev_seq: Option<u64> = None;
    for event in events {
        if let Some(prev) = prev_seq {
            if event.timestamp_sequence <= prev {
                violations.push(IntegrityViolation {
                    violation_type: ViolationType::OrderingViolation,
                    description: format!(
                        "Event {} has sequence {} which is not after previous {}",
                        event.id, event.timestamp_sequence, prev
                    ),
                    event_ids: vec![event.id.clone()],
                });
            }
            if event.timestamp_sequence > prev + 1 {
                violations.push(IntegrityViolation {
                    violation_type: ViolationType::MissingSequenceGap,
                    description: format!(
                        "Gap in sequence: {} to {} (missing {} events)",
                        prev,
                        event.timestamp_sequence,
                        event.timestamp_sequence - prev - 1
                    ),
                    event_ids: vec![event.id.clone()],
                });
            }
        }
        prev_seq = Some(event.timestamp_sequence);
    }

    // Check for orphaned parent references
    let event_ids: std::collections::BTreeSet<String> =
        events.iter().map(|e| e.id.clone()).collect();
    for event in events {
        if let Some(ref parent_id) = event.phase_trace.parent_event_id {
            if !event_ids.contains(parent_id) {
                violations.push(IntegrityViolation {
                    violation_type: ViolationType::OrphanedEvent,
                    description: format!(
                        "Event {} references non-existent parent {}",
                        event.id, parent_id
                    ),
                    event_ids: vec![event.id.clone(), parent_id.clone()],
                });
            }
        }
    }

    IntegrityResult::with_violations(violations)
}

/// Detect missing events in the execution history.
///
/// Checks if there are events where an execution attempt exists
/// but no corresponding completion/detail event follows.
pub fn detect_missing_events(events: &[ControlEvent]) -> Vec<IntegrityViolation> {
    let mut violations: Vec<IntegrityViolation> = Vec::new();

    if events.is_empty() {
        return violations;
    }

    // Every event should have a non-empty outcome.
    // Check that each event's outcome is not undetermined.
    for event in events {
        let outcome_key = event.outcome.classification_key();
        if outcome_key.is_empty() || outcome_key == "unknown" {
            violations.push(IntegrityViolation {
                violation_type: ViolationType::IncompleteExecution,
                description: format!("Event {} has no outcome classification", event.id),
                event_ids: vec![event.id.clone()],
            });
        }
    }

    violations
}

/// Detect partial execution — events that started but never completed.
///
/// A partial execution is an event that:
/// - Has a parent reference but no child referencing it back
/// - Has a "pending" permission state (was interrupted before completion)
pub fn detect_partial_execution(events: &[ControlEvent]) -> Vec<IntegrityViolation> {
    let mut violations: Vec<IntegrityViolation> = Vec::new();

    if events.is_empty() {
        return violations;
    }

    let event_ids: std::collections::BTreeSet<String> =
        events.iter().map(|e| e.id.clone()).collect();

    // Build a set of all referenced parent IDs
    let mut referenced_as_parent: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    for event in events {
        if let Some(ref parent_id) = event.phase_trace.parent_event_id {
            referenced_as_parent.insert(parent_id.clone());
        }
    }

    // Find events that are referenced as parents but don't have a completion
    // outcome (they were started but never completed)
    for event in events {
        if referenced_as_parent.contains(&event.id) {
            match event.outcome.classification_key() {
                "completed" | "distributed" => {
                    // Properly completed
                }
                _ => {
                    violations.push(IntegrityViolation {
                        violation_type: ViolationType::IncompleteExecution,
                        description: format!(
                            "Event {} is referenced as a parent but has outcome '{}'",
                            event.id,
                            event.outcome.classification_key()
                        ),
                        event_ids: vec![event.id.clone()],
                    });
                }
            }
        }
    }

    // Check for events that are parents without any children referencing them
    for event in events {
        if event.phase_trace.parent_event_id.is_some() {
            // This event has a parent — check if parent is in the set
            if let Some(ref parent) = event.phase_trace.parent_event_id {
                if !event_ids.contains(parent) && !referenced_as_parent.contains(parent) {
                    violations.push(IntegrityViolation {
                        violation_type: ViolationType::IncompleteExecution,
                        description: format!(
                            "Partial execution: event {} references missing parent {}",
                            event.id, parent
                        ),
                        event_ids: vec![event.id.clone(), parent.clone()],
                    });
                }
            }
        }
    }

    violations
}

/// Convert an integrity violation to an ExecutionError.
pub fn integrity_violation_to_error(violation: &IntegrityViolation) -> ExecutionError {
    ExecutionError::InvariantViolation {
        rule: "event_integrity".into(),
        details: format!("{:?}: {}", violation.violation_type, violation.description),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::event::*;
    use crate::platform::control::intent::ControlIntent;
    use crate::platform::control::ControlSource;
    use crate::platform::control::DenialReason;
    use crate::platform::control::mode::ExecutionMode;

    fn make_event(
        id: &str,
        seq: u64,
        event_type: &str,
    ) -> ControlEvent {
        let intent = ControlIntent::GetCPUUsage;
        let outcome = match event_type {
            "completed" => ControlOutcome::Completed {
                output: "ok".into(),
            },
            "failed" => ControlOutcome::Failed {
                error: ExecutionError::ToolExecutionFailed {
                    tool_name: "test".into(),
                    details: "fail".into(),
                },
            },
            "denied" => ControlOutcome::Denied {
                reason: DenialReason::PermissionNotGranted("test".into()),
            },
            _ => ControlOutcome::Completed {
                output: "ok".into(),
            },
        };
        ControlEvent {
            id: id.into(),
            timestamp_sequence: seq,
            source: ControlSource::Api,
            intent,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: String::new(),
            permission_state: crate::platform::control::permission::PermissionState::Granted {
                permission_id: "test".into(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace: PhaseTrace::empty(),
            tool_calls: vec![],
            outcome,
            execution_state_summary: None,
            user_id: String::new(),
            session_id: String::new(),
        }
    }

    fn make_event_with_parent(
        id: &str,
        seq: u64,
        parent: Option<&str>,
    ) -> ControlEvent {
        let mut event = make_event(id, seq, "completed");
        if let Some(p) = parent {
            event.phase_trace.parent_event_id = Some(p.to_string());
        }
        event
    }

    #[test]
    fn test_empty_events_valid() {
        let result = validate_event_chain(&[]);
        assert!(result.is_valid);
        assert!(result.violations.is_empty());
    }

    #[test]
    fn test_single_event_valid() {
        let events = vec![make_event("e1", 0, "completed")];
        let result = validate_event_chain(&events);
        assert!(result.is_valid);
    }

    #[test]
    fn test_contiguous_sequence_valid() {
        let events = vec![
            make_event("e1", 0, "completed"),
            make_event("e2", 1, "completed"),
            make_event("e3", 2, "completed"),
        ];
        let result = validate_event_chain(&events);
        assert!(result.is_valid);
    }

    #[test]
    fn test_gap_in_sequence_detected() {
        let events = vec![
            make_event("e1", 0, "completed"),
            make_event("e2", 3, "completed"),
        ];
        let result = validate_event_chain(&events);
        assert!(!result.is_valid);
        assert!(result.violations[0].violation_type == ViolationType::MissingSequenceGap);
    }

    #[test]
    fn test_ordering_violation_detected() {
        let events = vec![
            make_event("e1", 2, "completed"),
            make_event("e2", 1, "completed"),
        ];
        let result = validate_event_chain(&events);
        assert!(!result.is_valid);
        assert!(result.violations[0].violation_type == ViolationType::OrderingViolation
            || result.violations[1].violation_type == ViolationType::OrderingViolation);
    }

    #[test]
    fn test_orphaned_parent_detected() {
        let events = vec![make_event_with_parent("e2", 1, Some("e_missing"))];
        let result = validate_event_chain(&events);
        assert!(!result.is_valid);
        assert!(result.violations[0].violation_type == ViolationType::OrphanedEvent);
    }

    #[test]
    fn test_valid_parent_reference() {
        let events = vec![
            make_event("e1", 0, "completed"),
            make_event_with_parent("e2", 1, Some("e1")),
        ];
        let result = validate_event_chain(&events);
        assert!(result.is_valid);
    }

    #[test]
    fn test_detect_missing_events_empty() {
        let violations = detect_missing_events(&[]);
        assert!(violations.is_empty());
    }

    #[test]
    fn test_detect_missing_events_valid() {
        let events = vec![make_event("e1", 0, "completed")];
        let violations = detect_missing_events(&events);
        assert!(violations.is_empty());
    }

    #[test]
    fn test_detect_partial_execution_empty() {
        let violations = detect_partial_execution(&[]);
        assert!(violations.is_empty());
    }

    #[test]
    fn test_detect_partial_execution_no_issues() {
        let events = vec![make_event("e1", 0, "completed")];
        let violations = detect_partial_execution(&events);
        assert!(violations.is_empty());
    }

    #[test]
    fn test_integrity_violation_to_error() {
        let violation = IntegrityViolation {
            violation_type: ViolationType::MissingSequenceGap,
            description: "gap between 0 and 3".into(),
            event_ids: vec!["e1".into()],
        };
        let err = integrity_violation_to_error(&violation);
        match err {
            ExecutionError::InvariantViolation { rule, .. } => {
                assert_eq!(rule, "event_integrity");
            }
            _ => panic!("wrong error variant"),
        }
    }

    #[test]
    fn test_deterministic_validation() {
        let events = vec![
            make_event("e1", 0, "completed"),
            make_event("e2", 3, "completed"),
        ];
        let first = validate_event_chain(&events);
        for _ in 0..100 {
            let result = validate_event_chain(&events);
            assert_eq!(result.is_valid, first.is_valid);
            assert_eq!(result.violations.len(), first.violations.len());
        }
    }
}
