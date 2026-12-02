use crate::platform::agent::termination::TerminationReason;
use crate::platform::execution_graph::ExecutionGraphSnapshot;
use crate::platform::execution_graph::runtime::ExecutionGraphResult;
use crate::platform::memory::snapshot::MemoryGraphSnapshot;
use crate::platform::planner::plan::ModelIntent;
use crate::platform::planner::snapshot::PlanGraphSnapshot;

/// A frozen snapshot of a complete cognitive cycle.
///
/// Created once at the end of run_loop(). Immutable after creation.
/// Contains all state needed to inspect, replay, or analyze a session.
#[derive(Debug, Clone)]
pub struct CognitionSession {
    pub session_id: String,
    pub active_intent: ModelIntent,
    pub plan_graph: PlanGraphSnapshot,
    pub execution_graph_state: ExecutionGraphSnapshot,
    pub memory_context: MemoryGraphSnapshot,
    pub iteration_count: u32,
    pub termination_reason: Option<TerminationReason>,
    pub last_execution_result: Option<ExecutionGraphResult>,
}

impl CognitionSession {
    pub fn new(
        session_id: String,
        active_intent: ModelIntent,
        plan_graph: PlanGraphSnapshot,
        execution_graph_state: ExecutionGraphSnapshot,
        memory_context: MemoryGraphSnapshot,
        iteration_count: u32,
        termination_reason: Option<TerminationReason>,
        last_execution_result: Option<ExecutionGraphResult>,
    ) -> Self {
        CognitionSession {
            session_id,
            active_intent,
            plan_graph,
            execution_graph_state,
            memory_context,
            iteration_count,
            termination_reason,
            last_execution_result,
        }
    }

    /// Whether the loop terminated.
    pub fn is_terminated(&self) -> bool {
        self.termination_reason.is_some()
    }

    /// Human-readable summary of the session.
    pub fn summary(&self) -> String {
        let reason = self
            .termination_reason
            .as_ref()
            .map(|r| format!("{:?}", r))
            .unwrap_or_else(|| "running".into());
        format!(
            "Session {}: intent='{}' iterations={} termination={:?}",
            self.session_id, self.active_intent.query, self.iteration_count, reason
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::planner::snapshot::PlanGraphSnapshot;

    #[test]
    fn test_session_creation() {
        let session = CognitionSession::new(
            "test_session".into(),
            ModelIntent {
                query: "hello".into(),
                reasoning_depth: 3,
                tool_support: false,
            },
            PlanGraphSnapshot::default(),
            ExecutionGraphSnapshot {
                root_node_id: "r".into(),
                current_node_id: None,
                nodes: vec![],
                edges: vec![],
                node_count: 0,
                edge_count: 0,
                iteration_count: 0,
            },
            MemoryGraphSnapshot {
                nodes: vec![],
                edges: vec![],
                reverse_index: vec![],
                node_count: 0,
                edge_count: 0,
                sequence_counter: 0,
            },
            0,
            None,
            None,
        );
        assert!(!session.is_terminated());
        assert!(session.summary().contains("test_session"));
    }

    #[test]
    fn test_session_terminated() {
        let session = CognitionSession::new(
            "s".into(),
            ModelIntent {
                query: "q".into(),
                reasoning_depth: 3,
                tool_support: false,
            },
            PlanGraphSnapshot::default(),
            ExecutionGraphSnapshot {
                root_node_id: "r".into(),
                current_node_id: None,
                nodes: vec![],
                edges: vec![],
                node_count: 0,
                edge_count: 0,
                iteration_count: 0,
            },
            MemoryGraphSnapshot {
                nodes: vec![],
                edges: vec![],
                reverse_index: vec![],
                node_count: 0,
                edge_count: 0,
                sequence_counter: 0,
            },
            1,
            Some(TerminationReason::ExecutionCompleted),
            None,
        );
        assert!(session.is_terminated());
        assert!(session.summary().contains("ExecutionCompleted"));
    }

    #[test]
    fn test_session_clone() {
        let a = CognitionSession::new(
            "s".into(),
            ModelIntent {
                query: "q".into(),
                reasoning_depth: 3,
                tool_support: false,
            },
            PlanGraphSnapshot::default(),
            ExecutionGraphSnapshot {
                root_node_id: "r".into(),
                current_node_id: None,
                nodes: vec![],
                edges: vec![],
                node_count: 0,
                edge_count: 0,
                iteration_count: 0,
            },
            MemoryGraphSnapshot {
                nodes: vec![],
                edges: vec![],
                reverse_index: vec![],
                node_count: 0,
                edge_count: 0,
                sequence_counter: 0,
            },
            0,
            None,
            None,
        );
        let b = a.clone();
        assert_eq!(a.session_id, b.session_id);
    }

    #[test]
    fn test_100_run_session_determinism() {
        let first = CognitionSession::new(
            "s".into(),
            ModelIntent {
                query: "det".into(),
                reasoning_depth: 3,
                tool_support: false,
            },
            PlanGraphSnapshot::default(),
            ExecutionGraphSnapshot {
                root_node_id: "r".into(),
                current_node_id: None,
                nodes: vec![],
                edges: vec![],
                node_count: 0,
                edge_count: 0,
                iteration_count: 0,
            },
            MemoryGraphSnapshot {
                nodes: vec![],
                edges: vec![],
                reverse_index: vec![],
                node_count: 0,
                edge_count: 0,
                sequence_counter: 0,
            },
            0,
            None,
            None,
        );
        for _ in 0..100 {
            let s = CognitionSession::new(
                "s".into(),
                ModelIntent {
                    query: "det".into(),
                    reasoning_depth: 3,
                    tool_support: false,
                },
                PlanGraphSnapshot::default(),
                ExecutionGraphSnapshot {
                    root_node_id: "r".into(),
                    current_node_id: None,
                    nodes: vec![],
                    edges: vec![],
                    node_count: 0,
                    edge_count: 0,
                    iteration_count: 0,
                },
                MemoryGraphSnapshot {
                    nodes: vec![],
                    edges: vec![],
                    reverse_index: vec![],
                    node_count: 0,
                    edge_count: 0,
                    sequence_counter: 0,
                },
                0,
                None,
                None,
            );
            assert_eq!(s.session_id, first.session_id);
            assert_eq!(s.iteration_count, first.iteration_count);
        }
    }
}
