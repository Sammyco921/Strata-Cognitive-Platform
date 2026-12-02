use crate::platform::execution_graph::graph::{ExecutionEdge, ExecutionGraph, ExecutionNode};
use serde::{Deserialize, Serialize};

/// A frozen, serializable snapshot of an ExecutionGraph.
///
/// This is the ONLY representation exposed to:
/// - Service layer (read-only endpoints)
/// - UI (graph inspector mode)
/// - External API consumers
///
/// NO graph computation logic lives here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionGraphSnapshot {
    pub root_node_id: String,
    pub current_node_id: Option<String>,
    pub nodes: Vec<ExecutionNode>,
    pub edges: Vec<ExecutionEdge>,
    pub node_count: usize,
    pub edge_count: usize,
    pub iteration_count: u32,
}

impl ExecutionGraphSnapshot {
    pub fn from_graph(graph: &ExecutionGraph) -> Self {
        let mut nodes: Vec<ExecutionNode> = graph.nodes.values().cloned().collect();
        nodes.sort_by_key(|n| n.timestamp_sequence);

        ExecutionGraphSnapshot {
            root_node_id: graph.root_node_id.clone(),
            current_node_id: graph.current_node_id.clone(),
            nodes,
            edges: graph.edges.clone(),
            node_count: graph.node_count(),
            edge_count: graph.edge_count(),
            iteration_count: graph.iteration_count,
        }
    }

    pub fn get_node(&self, node_id: &str) -> Option<&ExecutionNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }

    pub fn get_children(&self, node_id: &str) -> Vec<&ExecutionNode> {
        let mut children: Vec<&ExecutionNode> = self
            .nodes
            .iter()
            .filter(|n| n.parent_node_id.as_deref() == Some(node_id))
            .collect();
        children.sort_by_key(|n| n.timestamp_sequence);
        children
    }

    pub fn get_path(&self) -> Vec<&ExecutionNode> {
        let mut path = Vec::new();
        let mut current = Some(self.root_node_id.as_str());
        while let Some(id) = current {
            if let Some(node) = self.get_node(id) {
                path.push(node);
                let children = self.get_children(id);
                if let Some(child) = children.last() {
                    current = Some(&child.node_id);
                } else {
                    current = None;
                }
            } else {
                current = None;
            }
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::execution_graph::graph::{
        ExecutionGraph, ModelIntentPayload, NodePayload, ToolCallPayload,
    };

    fn make_graph() -> ExecutionGraph {
        let mut graph = ExecutionGraph::new();
        let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "root".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let n2 = graph.add_node(Some(&n1), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "search".into(),
            args: "q".into(),
        }));
        graph.add_edge(&n1, &n2, crate::platform::execution_graph::graph::EdgeType::Triggers);
        graph
    }

    #[test]
    fn test_snapshot_from_graph() {
        let graph = make_graph();
        let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
        assert_eq!(snapshot.node_count, 2);
        assert_eq!(snapshot.edge_count, 1);
        assert_eq!(snapshot.root_node_id, graph.root_node_id);
    }

    #[test]
    fn test_snapshot_get_node() {
        let graph = make_graph();
        let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
        let first_id = &snapshot.nodes[0].node_id;
        assert!(snapshot.get_node(first_id).is_some());
        assert!(snapshot.get_node("nonexistent").is_none());
    }

    #[test]
    fn test_snapshot_get_children() {
        let graph = make_graph();
        let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
        let root_id = &snapshot.root_node_id;
        let children = snapshot.get_children(root_id);
        assert_eq!(children.len(), 1);
    }

    #[test]
    fn test_snapshot_get_path() {
        let graph = make_graph();
        let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
        let path = snapshot.get_path();
        assert_eq!(path.len(), 2);
    }

    #[test]
    fn test_snapshot_serialization() {
        let graph = make_graph();
        let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
        let json = serde_json::to_string(&snapshot).unwrap();
        let deserialized: ExecutionGraphSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(snapshot, deserialized);
    }

    #[test]
    fn test_snapshot_100_run_determinism() {
        let reference = {
            let graph = make_graph();
            ExecutionGraphSnapshot::from_graph(&graph)
        };

        for _ in 0..100 {
            let graph = make_graph();
            let snapshot = ExecutionGraphSnapshot::from_graph(&graph);
            assert_eq!(snapshot.node_count, reference.node_count);
            assert_eq!(snapshot.edge_count, reference.edge_count);
            for (a, b) in snapshot.nodes.iter().zip(reference.nodes.iter()) {
                assert_eq!(a.node_id, b.node_id);
                assert_eq!(a.node_type, b.node_type);
            }
        }
    }
}
