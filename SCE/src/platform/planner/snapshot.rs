use crate::platform::planner::plan::{PlanGraph, PlanNode};
use serde::{Deserialize, Serialize};

/// A frozen, serializable snapshot of a PlanGraph.
///
/// This is the ONLY representation exposed to:
/// - Service layer (read-only endpoints)
/// - UI (Plan Inspector View)
/// - External API consumers
///
/// NO graph computation logic lives here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanGraphSnapshot {
    pub root_node_id: String,
    pub nodes: Vec<PlanNode>,
    pub edges: Vec<(String, String)>,
    pub execution_order: Vec<String>,
    pub node_count: usize,
    pub edge_count: usize,
    pub validation_status: String,
}

impl Default for PlanGraphSnapshot {
    fn default() -> Self {
        PlanGraphSnapshot {
            root_node_id: String::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            execution_order: Vec::new(),
            node_count: 0,
            edge_count: 0,
            validation_status: "empty".into(),
        }
    }
}

impl PlanGraphSnapshot {
    pub fn from_graph(graph: &PlanGraph) -> Self {
        let mut nodes: Vec<PlanNode> = graph.nodes.values().cloned().collect();
        nodes.sort_by_key(|n| n.node_id.clone());

        let validation = match graph.validate_acyclic() {
            Ok(()) => "valid".to_string(),
            Err(e) => format!("invalid: {}", e),
        };

        PlanGraphSnapshot {
            root_node_id: graph.root_node_id.clone(),
            nodes,
            edges: graph.edges.clone(),
            execution_order: graph.execution_order_cache.clone(),
            node_count: graph.node_count(),
            edge_count: graph.edge_count(),
            validation_status: validation,
        }
    }

    pub fn get_node(&self, node_id: &str) -> Option<&PlanNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }

    pub fn get_children(&self, node_id: &str) -> Vec<&PlanNode> {
        let mut children: Vec<&PlanNode> = self
            .nodes
            .iter()
            .filter(|n| n.parent_node_id.as_deref() == Some(node_id))
            .collect();
        children.sort_by_key(|n| n.node_id.clone());
        children
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::planner::engine::PlannerEngine;
    use crate::platform::planner::plan::{ModelIntent, PlanGraph};

    fn make_graph() -> PlanGraph {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "snapshot test".into(),
            reasoning_depth: 3,
            tool_support: true,
        };
        engine.plan(&intent)
    }

    #[test]
    fn test_snapshot_from_graph() {
        let graph = make_graph();
        let snap = PlanGraphSnapshot::from_graph(&graph);
        assert_eq!(snap.node_count, graph.node_count());
        assert_eq!(snap.edge_count, graph.edge_count());
        assert_eq!(snap.root_node_id, graph.root_node_id);
        assert_eq!(snap.validation_status, "valid");
    }

    #[test]
    fn test_snapshot_get_node() {
        let graph = make_graph();
        let snap = PlanGraphSnapshot::from_graph(&graph);
        assert!(snap.get_node(&snap.root_node_id).is_some());
        assert!(snap.get_node("nonexistent").is_none());
    }

    #[test]
    fn test_snapshot_get_children() {
        let graph = make_graph();
        let snap = PlanGraphSnapshot::from_graph(&graph);
        let root_id = &snap.root_node_id;
        let children = snap.get_children(root_id);
        assert!(!children.is_empty());
        for child in &children {
            assert_eq!(child.parent_node_id.as_deref(), Some(root_id.as_str()));
        }
    }

    #[test]
    fn test_snapshot_execution_order() {
        let graph = make_graph();
        let snap = PlanGraphSnapshot::from_graph(&graph);
        assert_eq!(snap.execution_order.len(), graph.node_count());
        // Every node ID in execution_order exists in nodes
        for id in &snap.execution_order {
            assert!(snap.get_node(id).is_some());
        }
    }

    #[test]
    fn test_snapshot_serialization() {
        let graph = make_graph();
        let snap = PlanGraphSnapshot::from_graph(&graph);
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: PlanGraphSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(snap, deserialized);
    }

    #[test]
    fn test_snapshot_100_run_determinism() {
        let reference = {
            let graph = make_graph();
            PlanGraphSnapshot::from_graph(&graph)
        };

        for _ in 0..100 {
            let graph = make_graph();
            let snap = PlanGraphSnapshot::from_graph(&graph);
            assert_eq!(snap.node_count, reference.node_count);
            assert_eq!(snap.edge_count, reference.edge_count);
            assert_eq!(snap.execution_order, reference.execution_order);
            for (a, b) in snap.nodes.iter().zip(reference.nodes.iter()) {
                assert_eq!(a.node_id, b.node_id);
                assert_eq!(a.node_type, b.node_type);
                assert_eq!(a.payload, b.payload);
            }
        }
    }

    #[test]
    fn test_identical_graph_identical_snapshot() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "same output".into(),
            reasoning_depth: 3,
            tool_support: false,
        };
        let a = PlanGraphSnapshot::from_graph(&engine.plan(&intent));
        let b = PlanGraphSnapshot::from_graph(&engine.plan(&intent));
        assert_eq!(a, b);
    }
}
