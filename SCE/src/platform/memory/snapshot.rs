use crate::platform::memory::memory_graph::MemoryGraph;
use crate::platform::memory::memory_node::MemoryNode;
use serde::{Deserialize, Serialize};

/// A frozen, serializable snapshot of a MemoryGraph.
///
/// This is the ONLY representation exposed to:
/// - Service layer (read-only endpoints)
/// - UI (Memory Panel)
/// - External API consumers
///
/// NO graph computation logic lives here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryGraphSnapshot {
    pub nodes: Vec<MemoryNode>,
    pub edges: Vec<(String, String)>,
    pub reverse_index: Vec<(String, Vec<String>)>,
    pub node_count: usize,
    pub edge_count: usize,
    pub sequence_counter: u64,
}

impl MemoryGraphSnapshot {
    pub fn from_graph(graph: &MemoryGraph) -> Self {
        let mut nodes: Vec<MemoryNode> = graph.nodes.values().cloned().collect();
        nodes.sort_by(|a, b| a.node_id.cmp(&b.node_id));

        let mut reverse_index: Vec<(String, Vec<String>)> = graph
            .reverse_index
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        reverse_index.sort_by(|a, b| a.0.cmp(&b.0));

        MemoryGraphSnapshot {
            nodes,
            edges: graph.edges.clone(),
            reverse_index,
            node_count: graph.node_count(),
            edge_count: graph.edge_count(),
            sequence_counter: graph.sequence_counter(),
        }
    }

    pub fn get_node(&self, node_id: &str) -> Option<&MemoryNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::memory::engine::MemoryEngine;
    use crate::platform::planner::plan::ModelIntent;

    fn make_snapshot() -> MemoryGraphSnapshot {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&ModelIntent {
            query: "snapshot test".into(),
            reasoning_depth: 3,
            tool_support: false,
        });
        engine.snapshot()
    }

    #[test]
    fn test_snapshot_from_engine() {
        let snap = make_snapshot();
        assert_eq!(snap.node_count, 1);
        assert_eq!(snap.edge_count, 0);
    }

    #[test]
    fn test_snapshot_get_node() {
        let snap = make_snapshot();
        let first_id = &snap.nodes[0].node_id;
        assert!(snap.get_node(first_id).is_some());
        assert!(snap.get_node("nonexistent").is_none());
    }

    #[test]
    fn test_snapshot_serialization() {
        let snap = make_snapshot();
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: MemoryGraphSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(snap, deserialized);
    }

    #[test]
    fn test_snapshot_nodes_sorted() {
        let snap = make_snapshot();
        for i in 1..snap.nodes.len() {
            assert!(snap.nodes[i - 1].node_id <= snap.nodes[i].node_id);
        }
    }

    #[test]
    fn test_snapshot_100_run_determinism() {
        let reference = make_snapshot();

        for _ in 0..100 {
            let snap = make_snapshot();
            assert_eq!(snap.node_count, reference.node_count);
            assert_eq!(snap.edge_count, reference.edge_count);
            for (a, b) in snap.nodes.iter().zip(reference.nodes.iter()) {
                assert_eq!(a.node_id, b.node_id);
                assert!((a.importance_score - b.importance_score).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn test_snapshot_contains_reverse_index() {
        let snap = make_snapshot();
        assert!(!snap.reverse_index.is_empty());
        let has_observation = snap
            .reverse_index
            .iter()
            .any(|(k, _)| k == "observation");
        assert!(has_observation);
    }
}
