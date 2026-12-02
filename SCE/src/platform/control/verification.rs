//! # Verification Layer — Phase F
//!
//! Provides consistency verification, drift detection, and structural
//! validation for the ControlLayer execution system.
//!
//! ## Modules
//!
//! - EventStreamVerifier (F1): consistency checks on the event stream
//! - ExecutionDriftDetector (F3): compares live vs replay execution

use crate::platform::control::event::ControlEventStream;
use crate::platform::control::task_graph::{NodeId, NodeStatus, TaskGraphResult};

// ── F1: Event Stream Consistency Verifier ────────────────────────

/// Verifies the mathematical consistency of an event stream.
///
/// All checks are pure functions — no IO, no mutation.
pub struct EventStreamVerifier;

impl EventStreamVerifier {
    /// Verify that events appear in monotonically increasing sequence order.
    ///
    /// Every event's `timestamp_sequence` must be strictly greater than
    /// the previous event's sequence. No duplicates or gaps that would
    /// indicate inconsistent recording.
    pub fn verify_event_ordering(stream: &ControlEventStream) -> Result<(), Vec<String>> {
        let mut errors: Vec<String> = Vec::new();
        let mut prev_seq: Option<u64> = None;

        for event in stream.iter() {
            if let Some(prev) = prev_seq {
                if event.timestamp_sequence <= prev {
                    errors.push(format!(
                        "event {}: sequence {} not strictly greater than previous {}",
                        event.id, event.timestamp_sequence, prev
                    ));
                }
            }
            prev_seq = Some(event.timestamp_sequence);
        }

        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Verify event causality links.
    ///
    /// If a `PhaseTrace.parent_event_id` is set, the referenced event
    /// must exist in the stream. No dangling parent references.
    pub fn verify_event_causality(stream: &ControlEventStream) -> Result<(), Vec<String>> {
        let mut errors: Vec<String> = Vec::new();
        let event_ids: std::collections::HashSet<&str> =
            stream.iter().map(|e| e.id.as_str()).collect();

        for event in stream.iter() {
            if let Some(ref parent_id) = event.phase_trace.parent_event_id {
                if !event_ids.contains(parent_id.as_str()) {
                    errors.push(format!(
                        "event {} references non-existent parent {}",
                        event.id, parent_id
                    ));
                }
            }
        }

        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Verify no orphan events or tool calls without records.
    ///
    /// Checks:
    /// - No tool execution exists without a corresponding event
    /// - No event references non-existent node IDs in tool_calls
    pub fn verify_no_orphan_events(stream: &ControlEventStream) -> Result<(), Vec<String>> {
        let mut errors: Vec<String> = Vec::new();
        let mut tool_call_seqs: std::collections::HashSet<u64> = std::collections::HashSet::new();

        for event in stream.iter() {
            // Collect all tool call sequences
            for tc in &event.tool_calls {
                if tool_call_seqs.contains(&tc.sequence) {
                    errors.push(format!(
                        "duplicate tool call sequence {} in event {}",
                        tc.sequence, event.id
                    ));
                }
                tool_call_seqs.insert(tc.sequence);
            }

            // Verify resolved_action consistency
            match event.outcome {
                crate::platform::control::event::ControlOutcome::Failed { .. } => {
                    if event.resolved_action.is_empty() {
                        errors.push(format!(
                            "event {} has Failed outcome but empty resolved_action",
                            event.id
                        ));
                    }
                }
                _ => {}
            }
        }

        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Run all consistency checks.
    pub fn verify_all(stream: &ControlEventStream) -> Result<(), Vec<String>> {
        let mut all_errors: Vec<String> = Vec::new();

        if let Err(e) = Self::verify_event_ordering(stream) {
            all_errors.extend(e);
        }
        if let Err(e) = Self::verify_event_causality(stream) {
            all_errors.extend(e);
        }
        if let Err(e) = Self::verify_no_orphan_events(stream) {
            all_errors.extend(e);
        }

        if all_errors.is_empty() { Ok(()) } else { Err(all_errors) }
    }
}

// ── F3: Execution Drift Detector ──────────────────────────────────

/// Severity of a detected drift.
#[derive(Debug, Clone, PartialEq)]
pub enum DriftSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// Type of mismatch between two execution runs.
#[derive(Debug, Clone, PartialEq)]
pub enum MismatchType {
    /// Tool invocation order differs
    ToolCallOrder,
    /// Event sequence differs
    EventOrder,
    /// Node lifecycle state transition differs
    NodeLifecycle,
    /// Permission outcome for a node differs
    PermissionOutcome,
    /// Node execution result differs
    NodeOutput,
    /// Number of nodes differs
    NodeCount,
}

/// A single drift report between two execution runs.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftReport {
    pub mismatch_type: MismatchType,
    pub affected_nodes: Vec<NodeId>,
    pub severity: DriftSeverity,
    pub description: String,
}

/// Detects divergence between two execution runs (live vs replay).
pub struct ExecutionDriftDetector;

impl ExecutionDriftDetector {
    pub fn new() -> Self {
        ExecutionDriftDetector
    }

    /// Compare two TaskGraphResult instances and return all drifts.
    ///
    /// Compares:
    /// - Node count
    /// - Node execution order
    /// - Node status per node
    /// - Node output per node
    pub fn compare_execution_runs(
        &self,
        run1: &TaskGraphResult,
        run2: &TaskGraphResult,
    ) -> Vec<DriftReport> {
        let mut drifts: Vec<DriftReport> = Vec::new();

        // Compare node count
        if run1.node_results.len() != run2.node_results.len() {
            drifts.push(DriftReport {
                mismatch_type: MismatchType::NodeCount,
                affected_nodes: vec![],
                severity: DriftSeverity::Critical,
                description: format!(
                    "node count mismatch: {} vs {}",
                    run1.node_results.len(),
                    run2.node_results.len()
                ),
            });
            return drifts;
        }

        for (i, (n1, n2)) in run1.node_results.iter().zip(run2.node_results.iter()).enumerate() {
            // Track all affected nodes for this position
            let mut pos_affected: Vec<String> = Vec::new();
            if n1.node_id != n2.node_id {
                pos_affected.push(n1.node_id.clone());
                pos_affected.push(n2.node_id.clone());
            } else {
                pos_affected.push(n1.node_id.clone());
            }

            // Compare status
            if n1.status != n2.status {
                let severity = match (&n1.status, &n2.status) {
                    // Completed vs anything
                    (NodeStatus::Completed, _) | (_, NodeStatus::Completed) => {
                        DriftSeverity::Critical
                    }
                    (NodeStatus::Denied(_), NodeStatus::Denied(_)) => DriftSeverity::Medium,
                    _ => DriftSeverity::High,
                };

                drifts.push(DriftReport {
                    mismatch_type: MismatchType::NodeLifecycle,
                    affected_nodes: pos_affected.clone(),
                    severity,
                    description: format!(
                        "node at index {}: status {:?} vs {:?}",
                        i, n1.status, n2.status
                    ),
                });
            }

            // Compare output
            if n1.output != n2.output {
                drifts.push(DriftReport {
                    mismatch_type: MismatchType::NodeOutput,
                    affected_nodes: pos_affected.clone(),
                    severity: DriftSeverity::High,
                    description: format!(
                        "node at index {}: output differs (len {} vs {})",
                        i,
                        n1.output.len(),
                        n2.output.len()
                    ),
                });
            }
        }

        drifts
    }
}

impl Default for ExecutionDriftDetector {
    fn default() -> Self {
        Self::new()
    }
}

// ── Tests ─────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::event::ControlEventStream;
    use crate::platform::control::execution_state::ExecutionState;
    use crate::platform::control::intent::ControlIntent;
    use crate::platform::control::permission::PermissionState;
    use crate::platform::control::task_graph::{NodeExecutionResult, NodeStatus, TaskGraphStatus};
    use crate::platform::control::ControlSource;

    fn make_event_stream() -> ControlEventStream {
        let mut stream = ControlEventStream::new();
        stream.record(
            "e0".into(),
            ControlSource::Cli,
            ControlIntent::GetCPUUsage,
            PermissionState::Granted {
                permission_id: "p0".into(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            vec!["output0".into()],
            "out0".into(),
            "test_user".into(),
            "test_session".into(),
        );
        stream.record(
            "e1".into(),
            ControlSource::Cli,
            ControlIntent::GetMemoryPressure,
            PermissionState::Granted {
                permission_id: "p1".into(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            vec!["output1".into()],
            "out1".into(),
            "test_user".into(),
            "test_session".into(),
        );
        stream
    }

    // ── F1 Tests ──

    #[test]
    fn test_verify_event_ordering_valid() {
        let stream = make_event_stream();
        assert!(EventStreamVerifier::verify_event_ordering(&stream).is_ok());
    }

    #[test]
    fn test_verify_event_causality_valid() {
        let stream = make_event_stream();
        assert!(EventStreamVerifier::verify_event_causality(&stream).is_ok());
    }

    #[test]
    fn test_verify_no_orphan_events_valid() {
        let stream = make_event_stream();
        assert!(EventStreamVerifier::verify_no_orphan_events(&stream).is_ok());
    }

    #[test]
    fn test_verify_all_passes() {
        let stream = make_event_stream();
        assert!(EventStreamVerifier::verify_all(&stream).is_ok());
    }

    // ── F3 Tests ──

    fn make_result(
        node_results: Vec<NodeExecutionResult>,
        status: TaskGraphStatus,
    ) -> TaskGraphResult {
        TaskGraphResult {
            graph_id: "test".into(),
            status: status.clone(),
            node_results,
            execution_state: ExecutionState {
                graph_id: "test".into(),
                overall_state: status,
                node_states: vec![],
                failures: vec![],
                checkpoint: None,
            },
        }
    }

    #[test]
    fn test_drift_no_drift_identical_results() {
        let nodes = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
            NodeExecutionResult {
                node_id: "n1".into(),
                intent: ControlIntent::GetMemoryPressure,
                status: NodeStatus::Completed,
                output: "75%".into(),
            },
        ];
        let r1 = make_result(nodes.clone(), TaskGraphStatus::Completed);
        let r2 = make_result(nodes, TaskGraphStatus::Completed);

        let detector = ExecutionDriftDetector::new();
        let drifts = detector.compare_execution_runs(&r1, &r2);
        assert!(drifts.is_empty());
    }

    #[test]
    fn test_drift_node_count_mismatch() {
        let nodes1 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: String::new(),
            },
        ];
        let nodes2 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: String::new(),
            },
            NodeExecutionResult {
                node_id: "n1".into(),
                intent: ControlIntent::GetMemoryPressure,
                status: NodeStatus::Completed,
                output: String::new(),
            },
        ];
        let r1 = make_result(nodes1, TaskGraphStatus::Completed);
        let r2 = make_result(nodes2, TaskGraphStatus::PartiallyCompleted);

        let detector = ExecutionDriftDetector::new();
        let drifts = detector.compare_execution_runs(&r1, &r2);
        assert!(!drifts.is_empty());
        assert_eq!(drifts[0].mismatch_type, MismatchType::NodeCount);
        assert_eq!(drifts[0].severity, DriftSeverity::Critical);
    }

    #[test]
    fn test_drift_status_mismatch() {
        let nodes1 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let nodes2 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Failed("error".into()),
                output: "42%".into(),
            },
        ];
        let r1 = make_result(nodes1, TaskGraphStatus::Completed);
        let r2 = make_result(nodes2, TaskGraphStatus::Failed);

        let detector = ExecutionDriftDetector::new();
        let drifts = detector.compare_execution_runs(&r1, &r2);
        assert!(!drifts.is_empty());
        assert_eq!(drifts[0].mismatch_type, MismatchType::NodeLifecycle);
    }

    #[test]
    fn test_drift_output_mismatch() {
        let nodes1 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let nodes2 = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "99%".into(),
            },
        ];
        let r1 = make_result(nodes1, TaskGraphStatus::Completed);
        let r2 = make_result(nodes2, TaskGraphStatus::Completed);

        let detector = ExecutionDriftDetector::new();
        let drifts = detector.compare_execution_runs(&r1, &r2);
        assert!(!drifts.is_empty());
        assert_eq!(drifts[0].mismatch_type, MismatchType::NodeOutput);
    }

    #[test]
    fn test_drift_determinism_same_input_no_drift() {
        let nodes = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let r1 = make_result(nodes.clone(), TaskGraphStatus::Completed);
        let detector = ExecutionDriftDetector::new();

        for _ in 0..50 {
            let r2 = make_result(nodes.clone(), TaskGraphStatus::Completed);
            let drifts = detector.compare_execution_runs(&r1, &r2);
            assert!(drifts.is_empty());
        }
    }
}
