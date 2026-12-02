//! # Strict Replay Engine — Phase F (F2)
//!
//! Enforces that replay execution is identical to live execution
//! down to the execution trace level.
//!
//! ## Constraints
//!
//! - NO execution — this is a comparison engine only
//! - NO persistence — operates on in-memory traces
//! - NO autonomy — pure verification

use crate::platform::control::event::ControlEventStream;
use crate::platform::control::task_graph::TaskGraphResult;
use crate::platform::control::verification::{
    DriftReport, DriftSeverity, ExecutionDriftDetector, MismatchType,
};
use crate::platform::control::verification::EventStreamVerifier;

/// Replay mode for the strict replay engine.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayMode {
    /// Full deterministic comparison — all traces must match
    Strict,
}

/// Result of comparing live vs replay execution.
#[derive(Debug, Clone)]
pub struct ReplayResult {
    /// True if replay matches live execution with zero drift
    pub matched: bool,
    /// Drift report if mismatches were found
    pub drift_report: Option<Vec<DriftReport>>,
}

/// Engine for comparing live execution against replay.
///
/// Does NOT execute anything — compares traces only.
pub struct StrictReplayEngine {
    #[allow(dead_code)]
    mode: ReplayMode,
    drift_detector: ExecutionDriftDetector,
}

impl StrictReplayEngine {
    pub fn new() -> Self {
        StrictReplayEngine {
            mode: ReplayMode::Strict,
            drift_detector: ExecutionDriftDetector::new(),
        }
    }

    /// Compare a live execution run against a replay run.
    ///
    /// Returns a ReplayResult indicating whether the two runs match
    /// and any drift reports if they don't.
    pub fn replay_with_trace_comparison(
        &self,
        live_result: &TaskGraphResult,
        replay_result: &TaskGraphResult,
        live_events: &ControlEventStream,
        replay_events: &ControlEventStream,
    ) -> ReplayResult {
        let mut all_drifts: Vec<DriftReport> = Vec::new();

        // 1. Compare event stream consistency
        // Both streams must individually be valid
        if let Err(errors) = EventStreamVerifier::verify_all(live_events) {
            all_drifts.push(DriftReport {
                mismatch_type: MismatchType::EventOrder,
                affected_nodes: vec![],
                severity: DriftSeverity::Critical,
                description: format!("live event stream invalid: {:?}", errors),
            });
        }
        if let Err(errors) = EventStreamVerifier::verify_all(replay_events) {
            all_drifts.push(DriftReport {
                mismatch_type: MismatchType::EventOrder,
                affected_nodes: vec![],
                severity: DriftSeverity::Critical,
                description: format!("replay event stream invalid: {:?}", errors),
            });
        }

        // 2. Compare event count
        let live_count = live_events.event_count();
        let replay_count = replay_events.event_count();
        if live_count != replay_count {
            all_drifts.push(DriftReport {
                mismatch_type: MismatchType::EventOrder,
                affected_nodes: vec![],
                severity: DriftSeverity::Critical,
                description: format!(
                    "event count mismatch: live={} replay={}",
                    live_count, replay_count
                ),
            });
        }

        // 3. Compare event ordering and content
        for (i, (live_event, replay_event)) in
            live_events.iter().zip(replay_events.iter()).enumerate()
        {
            if live_event.timestamp_sequence != replay_event.timestamp_sequence {
                all_drifts.push(DriftReport {
                    mismatch_type: MismatchType::EventOrder,
                    affected_nodes: vec![],
                    severity: DriftSeverity::Critical,
                    description: format!(
                        "event at index {}: seq {} vs {}",
                        i, live_event.timestamp_sequence, replay_event.timestamp_sequence
                    ),
                });
            }
        }

        // 4. Compare execution results
        let exec_drifts = self.drift_detector.compare_execution_runs(live_result, replay_result);
        all_drifts.extend(exec_drifts);

        if all_drifts.is_empty() {
            ReplayResult {
                matched: true,
                drift_report: None,
            }
        } else {
            ReplayResult {
                matched: false,
                drift_report: Some(all_drifts),
            }
        }
    }
}

impl Default for StrictReplayEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ── Tests ─────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::execution_state::ExecutionState;
    use crate::platform::control::intent::ControlIntent;
    use crate::platform::control::task_graph::{NodeExecutionResult, NodeStatus, TaskGraphStatus};
    use crate::platform::control::permission::PermissionState;
    use crate::platform::control::ControlSource;

    fn make_result(nodes: Vec<NodeExecutionResult>, status: TaskGraphStatus) -> TaskGraphResult {
        TaskGraphResult {
            graph_id: "test".into(),
            status: status.clone(),
            node_results: nodes,
            execution_state: ExecutionState {
                graph_id: "test".into(),
                overall_state: status,
                node_states: vec![],
                failures: vec![],
                checkpoint: None,
            },
        }
    }

    fn make_event_stream(event_count: usize) -> ControlEventStream {
        let mut stream = ControlEventStream::new();
        for i in 0..event_count {
            stream.record(
                format!("e{}", i),
                ControlSource::Cli,
                match i {
                    0 => ControlIntent::GetCPUUsage,
                    1 => ControlIntent::GetMemoryPressure,
                    _ => ControlIntent::GetBatteryHealth,
                },
                PermissionState::Granted {
                    permission_id: format!("p{}", i),
                    tier: crate::platform::control::permission::PermissionTier::ReadOnly,
                },
                vec![format!("output{}", i)],
                format!("out{}", i),
                "test_user".into(),
                "test_session".into(),
            );
        }
        stream
    }

    #[test]
    fn test_strict_replay_identical() {
        let nodes = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let result = make_result(nodes, TaskGraphStatus::Completed);
        let events = make_event_stream(1);

        let engine = StrictReplayEngine::new();
        let replay = engine.replay_with_trace_comparison(
            &result, &result, &events, &events,
        );
        assert!(replay.matched);
        assert!(replay.drift_report.is_none());
    }

    #[test]
    fn test_strict_replay_event_count_mismatch() {
        let nodes = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let result = make_result(nodes, TaskGraphStatus::Completed);
        let live_events = make_event_stream(2);
        let replay_events = make_event_stream(1);

        let engine = StrictReplayEngine::new();
        let replay = engine.replay_with_trace_comparison(
            &result, &result, &live_events, &replay_events,
        );
        assert!(!replay.matched);
        assert!(replay.drift_report.is_some());
    }

    #[test]
    fn test_strict_replay_node_lifecycle_drift() {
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
        let live = make_result(nodes1, TaskGraphStatus::Completed);
        let replay = make_result(nodes2, TaskGraphStatus::Failed);
        let events = make_event_stream(1);

        let engine = StrictReplayEngine::new();
        let result = engine.replay_with_trace_comparison(
            &live, &replay, &events, &events,
        );
        assert!(!result.matched);
        assert!(result.drift_report.is_some());
    }

    #[test]
    fn test_strict_replay_determinism() {
        let nodes = vec![
            NodeExecutionResult {
                node_id: "n0".into(),
                intent: ControlIntent::GetCPUUsage,
                status: NodeStatus::Completed,
                output: "42%".into(),
            },
        ];
        let result = make_result(nodes, TaskGraphStatus::Completed);
        let events = make_event_stream(1);
        let engine = StrictReplayEngine::new();

        let first = engine.replay_with_trace_comparison(
            &result, &result, &events, &events,
        );
        for _ in 0..50 {
            let r = engine.replay_with_trace_comparison(
                &result, &result, &events, &events,
            );
            assert_eq!(r.matched, first.matched);
        }
    }
}
