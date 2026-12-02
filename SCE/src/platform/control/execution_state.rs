//! # Execution State — Phase E
//!
//! Tracks the lifecycle of each node in a TaskGraph execution.
//! Provides deterministic recovery metadata without persistence,
//! retries, or autonomous behavior.

use crate::platform::control::error::ExecutionError;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::task_graph::{GraphId, NodeId, TaskGraphStatus};

// ── Node Lifecycle State ──────────────────────────────────────────

/// Lifecycle state of a single TaskGraph node.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeState {
    NotStarted,
    Running,
    Completed,
    Failed(String),
    Skipped,
}

/// Per-node execution tracking record.
#[derive(Debug, Clone)]
pub struct NodeExecutionState {
    pub node_id: NodeId,
    pub intent: ControlIntent,
    pub state: NodeState,
    pub start_sequence: u64,
    pub completion_sequence: Option<u64>,
    pub error: Option<String>,
}

// ── Execution State ───────────────────────────────────────────────

/// Durable execution state for a complete TaskGraph execution.
#[derive(Debug, Clone)]
pub struct ExecutionState {
    pub graph_id: GraphId,
    pub overall_state: TaskGraphStatus,
    pub node_states: Vec<NodeExecutionState>,
    pub failures: Vec<NodeFailureRecord>,
    pub checkpoint: Option<ExecutionCheckpoint>,
}

// ── Checkpoint (E3) ───────────────────────────────────────────────

/// Deterministic snapshot of execution progress.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionCheckpoint {
    pub graph_id: GraphId,
    pub completed: Vec<NodeId>,
    pub failed: Vec<NodeId>,
    pub pending: Vec<NodeId>,
    pub last_completed: Option<NodeId>,
}

// ── Failure Record (E6) ───────────────────────────────────────────

/// Captures what failed and why.
#[derive(Debug, Clone)]
pub struct NodeFailureRecord {
    pub node_id: NodeId,
    pub intent: ControlIntent,
    pub error: ExecutionError,
    pub dependency_status: Vec<String>,
}

// ── Execution Summary (E5) ────────────────────────────────────────

/// Lightweight summary of execution outcome for events.
#[derive(Debug, Clone)]
pub struct ExecutionStateSummary {
    pub completed_count: u32,
    pub failed_count: u32,
    pub pending_count: u32,
}

// ── Resume Analysis (E4) ──────────────────────────────────────────

/// Result of analyzing an ExecutionState for resumability.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumeAnalysis {
    pub resumable: bool,
    pub next_node_ids: Vec<NodeId>,
    pub blocked_nodes: Vec<NodeId>,
    pub completed_nodes: Vec<NodeId>,
}

// ── Lifecycle Enforcement ─────────────────────────────────────────

/// Validate a node state transition.
///
/// Valid transitions:
///   NotStarted → Running
///   Running    → Completed
///   Running    → Failed
///   NotStarted → Skipped
///
/// Everything else is invalid.
pub fn validate_transition(from: &NodeState, to: &NodeState) -> Result<(), String> {
    match (from, to) {
        (NodeState::NotStarted, NodeState::Running) => Ok(()),
        (NodeState::Running, NodeState::Completed) => Ok(()),
        (NodeState::Running, NodeState::Failed(_)) => Ok(()),
        (NodeState::NotStarted, NodeState::Skipped) => Ok(()),
        _ => Err(format!(
            "invalid transition: {:?} -> {:?}",
            from, to
        )),
    }
}

// ── Execution State Builder ───────────────────────────────────────

/// Create a fresh ExecutionState from a TaskGraph.
///
/// All nodes are initialised as NotStarted.
pub fn new_execution_state(graph_id: &str, nodes: &[(NodeId, ControlIntent)]) -> ExecutionState {
    let node_states = nodes
        .iter()
        .map(|(id, intent)| NodeExecutionState {
            node_id: id.clone(),
            intent: intent.clone(),
            state: NodeState::NotStarted,
            start_sequence: 0,
            completion_sequence: None,
            error: None,
        })
        .collect();

    ExecutionState {
        graph_id: graph_id.to_string(),
        overall_state: TaskGraphStatus::Created,
        node_states,
        failures: Vec::new(),
        checkpoint: None,
    }
}

/// Mark a node as Running. Returns error on invalid transition.
pub fn mark_running(
    state: &mut ExecutionState,
    node_id: &str,
    sequence: u64,
) -> Result<(), String> {
    let ns = state
        .node_states
        .iter_mut()
        .find(|n| n.node_id == node_id)
        .ok_or_else(|| format!("node {} not found", node_id))?;

    validate_transition(&ns.state, &NodeState::Running)?;
    ns.state = NodeState::Running;
    ns.start_sequence = sequence;
    Ok(())
}

/// Mark a node as Completed. Returns error on invalid transition.
pub fn mark_completed(
    state: &mut ExecutionState,
    node_id: &str,
    sequence: u64,
) -> Result<(), String> {
    let ns = state
        .node_states
        .iter_mut()
        .find(|n| n.node_id == node_id)
        .ok_or_else(|| format!("node {} not found", node_id))?;

    validate_transition(&ns.state, &NodeState::Completed)?;
    ns.state = NodeState::Completed;
    ns.completion_sequence = Some(sequence);
    Ok(())
}

/// Mark a node as Failed. Returns error on invalid transition.
pub fn mark_failed(
    state: &mut ExecutionState,
    node_id: &str,
    sequence: u64,
    error: String,
) -> Result<(), String> {
    let ns = state
        .node_states
        .iter_mut()
        .find(|n| n.node_id == node_id)
        .ok_or_else(|| format!("node {} not found", node_id))?;

    validate_transition(&ns.state, &NodeState::Failed(error.clone()))?;
    ns.state = NodeState::Failed(error);
    ns.completion_sequence = Some(sequence);
    Ok(())
}

/// Mark a node as Skipped. Returns error on invalid transition.
pub fn mark_skipped(
    state: &mut ExecutionState,
    node_id: &str,
) -> Result<(), String> {
    let ns = state
        .node_states
        .iter_mut()
        .find(|n| n.node_id == node_id)
        .ok_or_else(|| format!("node {} not found", node_id))?;

    validate_transition(&ns.state, &NodeState::Skipped)?;
    ns.state = NodeState::Skipped;
    Ok(())
}

// ── Checkpoint Generation (E3) ────────────────────────────────────

/// Build a deterministic checkpoint from ExecutionState.
///
/// Pure function: no IO, no mutation.
pub fn build_checkpoint(state: &ExecutionState) -> ExecutionCheckpoint {
    let completed: Vec<NodeId> = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::Completed)
        .map(|n| n.node_id.clone())
        .collect();

    let failed: Vec<NodeId> = state
        .node_states
        .iter()
        .filter(|n| matches!(n.state, NodeState::Failed(_)))
        .map(|n| n.node_id.clone())
        .collect();

    let pending: Vec<NodeId> = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::NotStarted || n.state == NodeState::Skipped)
        .map(|n| n.node_id.clone())
        .collect();

    // Last completed = highest completion_sequence among completed nodes
    let last_completed = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::Completed)
        .max_by_key(|n| n.completion_sequence)
        .map(|n| n.node_id.clone());

    ExecutionCheckpoint {
        graph_id: state.graph_id.clone(),
        completed,
        failed,
        pending,
        last_completed,
    }
}

// ── Resume Analysis (E4) ──────────────────────────────────────────

/// Analyse an ExecutionState to determine resumability.
///
/// Rules:
/// - If graph completed → not resumable
/// - If graph still running → not resumable
/// - If graph failed → resumable (if there are pending non-blocked nodes)
///
/// Pure function: no IO, no execution.
pub fn analyze_resume(state: &ExecutionState) -> ResumeAnalysis {
    let completed_nodes: Vec<NodeId> = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::Completed)
        .map(|n| n.node_id.clone())
        .collect();

    match state.overall_state {
        TaskGraphStatus::Completed => ResumeAnalysis {
            resumable: false,
            next_node_ids: vec![],
            blocked_nodes: vec![],
            completed_nodes,
        },
        TaskGraphStatus::Running => ResumeAnalysis {
            resumable: false,
            next_node_ids: vec![],
            blocked_nodes: vec![],
            completed_nodes,
        },
        TaskGraphStatus::Failed | TaskGraphStatus::PartiallyCompleted => {
            // Determine which completed nodes are needed by pending nodes
            // We can't access the full graph here, so we check: any pending
            // nodes whose dependencies haven't all failed can be next.
            // For the purposes of this pure function, we use a simplified rule:
            // any non-failed, non-completed, non-running node is a candidate.
            let pending: Vec<NodeId> = state
                .node_states
                .iter()
                .filter(|n| n.state == NodeState::NotStarted)
                .map(|n| n.node_id.clone())
                .collect();

            let blocked: Vec<NodeId> = state
                .node_states
                .iter()
                .filter(|n| n.state == NodeState::Skipped)
                .map(|n| n.node_id.clone())
                .collect();

            ResumeAnalysis {
                resumable: !pending.is_empty(),
                next_node_ids: pending,
                blocked_nodes: blocked,
                completed_nodes,
            }
        }
        _ => ResumeAnalysis {
            resumable: false,
            next_node_ids: vec![],
            blocked_nodes: vec![],
            completed_nodes,
        },
    }
}

/// Build an ExecutionStateSummary from an ExecutionState.
pub fn build_summary(state: &ExecutionState) -> ExecutionStateSummary {
    let completed_count = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::Completed)
        .count() as u32;
    let failed_count = state
        .node_states
        .iter()
        .filter(|n| matches!(n.state, NodeState::Failed(_)))
        .count() as u32;
    let pending_count = state
        .node_states
        .iter()
        .filter(|n| n.state == NodeState::NotStarted || n.state == NodeState::Skipped)
        .count() as u32;

    ExecutionStateSummary {
        completed_count,
        failed_count,
        pending_count,
    }
}

// ── Tests ─────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::task_graph::TaskGraphStatus;

    fn sample_state() -> ExecutionState {
        let nodes = vec![
            ("n0".into(), ControlIntent::GetCPUUsage),
            ("n1".into(), ControlIntent::GetMemoryPressure),
            ("n2".into(), ControlIntent::GetBatteryHealth),
        ];
        new_execution_state("test_graph", &nodes)
    }

    // ── Transition Tests ──

    #[test]
    fn test_valid_transition_not_started_to_running() {
        assert!(validate_transition(&NodeState::NotStarted, &NodeState::Running).is_ok());
    }

    #[test]
    fn test_valid_transition_running_to_completed() {
        assert!(validate_transition(&NodeState::Running, &NodeState::Completed).is_ok());
    }

    #[test]
    fn test_valid_transition_running_to_failed() {
        assert!(validate_transition(&NodeState::Running, &NodeState::Failed("err".into())).is_ok());
    }

    #[test]
    fn test_valid_transition_not_started_to_skipped() {
        assert!(validate_transition(&NodeState::NotStarted, &NodeState::Skipped).is_ok());
    }

    #[test]
    fn test_invalid_transition_completed_to_running() {
        assert!(validate_transition(&NodeState::Completed, &NodeState::Running).is_err());
    }

    #[test]
    fn test_invalid_transition_skipped_to_running() {
        assert!(validate_transition(&NodeState::Skipped, &NodeState::Running).is_err());
    }

    #[test]
    fn test_invalid_transition_not_started_to_completed() {
        assert!(validate_transition(&NodeState::NotStarted, &NodeState::Completed).is_err());
    }

    #[test]
    fn test_invalid_transition_failed_to_completed() {
        assert!(validate_transition(&NodeState::Failed("x".into()), &NodeState::Completed).is_err());
    }

    // ── Mark Functions ──

    #[test]
    fn test_mark_running() {
        let mut state = sample_state();
        assert!(mark_running(&mut state, "n0", 1).is_ok());
        assert_eq!(state.node_states[0].state, NodeState::Running);
        assert_eq!(state.node_states[0].start_sequence, 1);
    }

    #[test]
    fn test_mark_completed() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        assert!(mark_completed(&mut state, "n0", 2).is_ok());
        assert_eq!(state.node_states[0].state, NodeState::Completed);
        assert_eq!(state.node_states[0].completion_sequence, Some(2));
    }

    #[test]
    fn test_mark_failed() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        assert!(mark_failed(&mut state, "n0", 2, "oops".into()).is_ok());
        assert_eq!(state.node_states[0].state, NodeState::Failed("oops".into()));
        assert_eq!(state.node_states[0].completion_sequence, Some(2));
    }

    #[test]
    fn test_mark_skipped() {
        let mut state = sample_state();
        assert!(mark_skipped(&mut state, "n0").is_ok());
        assert_eq!(state.node_states[0].state, NodeState::Skipped);
    }

    #[test]
    fn test_invalid_transition_rejected() {
        let mut state = sample_state();
        // Cannot go from NotStarted to Completed
        assert!(mark_completed(&mut state, "n0", 1).is_err());

        // Cannot go from Skipped to Running
        mark_skipped(&mut state, "n1").unwrap();
        assert!(mark_running(&mut state, "n1", 2).is_err());
    }

    #[test]
    fn test_no_backwards_transitions() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        // Cannot go back to Running
        assert!(mark_running(&mut state, "n0", 3).is_err());
        // Cannot go back to Failed
        assert!(mark_failed(&mut state, "n0", 3, "late".into()).is_err());
    }

    // ── Checkpoint Tests (E3) ──

    #[test]
    fn test_checkpoint_all_completed() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        mark_running(&mut state, "n1", 3).unwrap();
        mark_completed(&mut state, "n1", 4).unwrap();
        mark_running(&mut state, "n2", 5).unwrap();
        mark_completed(&mut state, "n2", 6).unwrap();
        state.overall_state = TaskGraphStatus::Completed;

        let cp = build_checkpoint(&state);
        assert_eq!(cp.completed.len(), 3);
        assert!(cp.failed.is_empty());
        assert!(cp.pending.is_empty());
        assert_eq!(cp.last_completed, Some("n2".into()));
    }

    #[test]
    fn test_checkpoint_mid_graph_failure() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        mark_running(&mut state, "n1", 3).unwrap();
        mark_failed(&mut state, "n1", 4, "permission denied".into()).unwrap();
        state.overall_state = TaskGraphStatus::Failed;

        let cp = build_checkpoint(&state);
        assert_eq!(cp.completed, vec!["n0"]);
        assert_eq!(cp.failed, vec!["n1"]);
        assert!(!cp.pending.is_empty()); // n2 still pending
        assert_eq!(cp.last_completed, Some("n0".into()));
    }

    #[test]
    fn test_checkpoint_determinism() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        state.overall_state = TaskGraphStatus::PartiallyCompleted;

        let first = build_checkpoint(&state);
        for _ in 0..50 {
            let cp = build_checkpoint(&state);
            assert_eq!(cp, first);
        }
    }

    // ── Resume Analysis Tests (E4) ──

    #[test]
    fn test_resume_completed_graph_not_resumable() {
        let mut state = sample_state();
        for i in 0..3 {
            let id = format!("n{}", i);
            mark_running(&mut state, &id, i as u64 * 2 + 1).unwrap();
            mark_completed(&mut state, &id, i as u64 * 2 + 2).unwrap();
        }
        state.overall_state = TaskGraphStatus::Completed;

        let analysis = analyze_resume(&state);
        assert!(!analysis.resumable);
        assert!(analysis.next_node_ids.is_empty());
    }

    #[test]
    fn test_resume_failed_graph_resumable() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        mark_running(&mut state, "n1", 3).unwrap();
        mark_failed(&mut state, "n1", 4, "error".into()).unwrap();
        state.overall_state = TaskGraphStatus::Failed;

        let analysis = analyze_resume(&state);
        assert!(analysis.resumable);
        assert_eq!(analysis.next_node_ids, vec!["n2"]);
        assert_eq!(analysis.completed_nodes, vec!["n0"]);
    }

    #[test]
    fn test_resume_running_graph_not_resumable() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        state.overall_state = TaskGraphStatus::Running;

        let analysis = analyze_resume(&state);
        assert!(!analysis.resumable);
    }

    #[test]
    fn test_resume_analysis_determinism() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        mark_running(&mut state, "n1", 3).unwrap();
        mark_failed(&mut state, "n1", 4, "err".into()).unwrap();

        let first = analyze_resume(&state);
        for _ in 0..50 {
            assert_eq!(analyze_resume(&state), first);
        }
    }

    // ── Summary Tests (E5) ──

    #[test]
    fn test_build_summary_all_completed() {
        let mut state = sample_state();
        for i in 0..3 {
            let id = format!("n{}", i);
            mark_running(&mut state, &id, i as u64 * 2 + 1).unwrap();
            mark_completed(&mut state, &id, i as u64 * 2 + 2).unwrap();
        }
        let summary = build_summary(&state);
        assert_eq!(summary.completed_count, 3);
        assert_eq!(summary.failed_count, 0);
        assert_eq!(summary.pending_count, 0);
    }

    #[test]
    fn test_build_summary_mixed() {
        let mut state = sample_state();
        mark_running(&mut state, "n0", 1).unwrap();
        mark_completed(&mut state, "n0", 2).unwrap();
        mark_running(&mut state, "n1", 3).unwrap();
        mark_failed(&mut state, "n1", 4, "fail".into()).unwrap();
        // n2 stays NotStarted

        let summary = build_summary(&state);
        assert_eq!(summary.completed_count, 1);
        assert_eq!(summary.failed_count, 1);
        assert_eq!(summary.pending_count, 1);
    }
}
