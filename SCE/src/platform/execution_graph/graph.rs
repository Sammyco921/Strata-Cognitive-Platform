use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type NodeId = String;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeType {
    ModelIntent,
    ToolCall,
    ToolResult,
    ProviderRequest,
    ProviderResponse,
}

impl NodeType {
    pub fn short(&self) -> &'static str {
        match self {
            NodeType::ModelIntent => "intent",
            NodeType::ToolCall => "tool_call",
            NodeType::ToolResult => "tool_result",
            NodeType::ProviderRequest => "provider_req",
            NodeType::ProviderResponse => "provider_resp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelIntentPayload {
    pub query: String,
    pub reasoning_depth: u8,
    pub tool_support: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallPayload {
    pub tool_name: String,
    pub args: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolResultPayload {
    pub tool_name: String,
    pub result: String,
    pub success: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderRequestPayload {
    pub query: String,
    pub provider_id: String,
    pub tier: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderResponsePayload {
    pub content: String,
    pub provider_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodePayload {
    ModelIntent(ModelIntentPayload),
    ToolCall(ToolCallPayload),
    ToolResult(ToolResultPayload),
    ProviderRequest(ProviderRequestPayload),
    ProviderResponse(ProviderResponsePayload),
}

impl NodePayload {
    pub fn node_type(&self) -> NodeType {
        match self {
            NodePayload::ModelIntent(_) => NodeType::ModelIntent,
            NodePayload::ToolCall(_) => NodeType::ToolCall,
            NodePayload::ToolResult(_) => NodeType::ToolResult,
            NodePayload::ProviderRequest(_) => NodeType::ProviderRequest,
            NodePayload::ProviderResponse(_) => NodeType::ProviderResponse,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionNode {
    pub node_id: NodeId,
    pub node_type: NodeType,
    pub timestamp_sequence: u64,
    pub payload: NodePayload,
    pub parent_node_id: Option<NodeId>,
    pub depth: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeType {
    Triggers,
    RespondsTo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionEdge {
    pub from_node_id: NodeId,
    pub to_node_id: NodeId,
    pub edge_type: EdgeType,
}

impl ExecutionEdge {
    pub fn new(from: impl Into<String>, to: impl Into<String>, edge_type: EdgeType) -> Self {
        ExecutionEdge {
            from_node_id: from.into(),
            to_node_id: to.into(),
            edge_type,
        }
    }
}

fn deterministic_node_id(seq: u64, parent: Option<&str>, node_type: &NodeType, extra: &str) -> NodeId {
    let parent_part = parent.unwrap_or("root");
    format!("{}_{}_{}_{}", node_type.short(), seq, parent_part, extra)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionGraph {
    pub nodes: BTreeMap<NodeId, ExecutionNode>,
    pub edges: Vec<ExecutionEdge>,
    pub root_node_id: NodeId,
    pub current_node_id: Option<NodeId>,
    sequence_counter: u64,
    pub max_iterations: u32,
    pub iteration_count: u32,
}

impl ExecutionGraph {
    pub fn new() -> Self {
        ExecutionGraph {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            root_node_id: String::new(),
            current_node_id: None,
            sequence_counter: 0,
            max_iterations: 10,
            iteration_count: 0,
        }
    }

    pub fn add_node(
        &mut self,
        parent_id: Option<&str>,
        payload: NodePayload,
    ) -> NodeId {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;
        let node_type = payload.node_type();
        let extra = match &payload {
            NodePayload::ModelIntent(p) => {
                if p.query.is_empty() { "empty" } else { &p.query[..p.query.len().min(16)] }
            },
            NodePayload::ToolCall(p) => &p.tool_name,
            NodePayload::ToolResult(p) => &p.tool_name,
            NodePayload::ProviderRequest(p) => &p.provider_id,
            NodePayload::ProviderResponse(p) => &p.provider_id,
        };
        let node_id = deterministic_node_id(seq, parent_id, &node_type, extra);
        let depth = parent_id
            .and_then(|pid| self.nodes.get(pid))
            .map(|p| p.depth + 1)
            .unwrap_or(0);
        let node = ExecutionNode {
            node_id: node_id.clone(),
            node_type,
            timestamp_sequence: seq,
            payload,
            parent_node_id: parent_id.map(|s| s.to_string()),
            depth,
        };
        if self.root_node_id.is_empty() && parent_id.is_none() {
            self.root_node_id = node_id.clone();
        }
        self.nodes.insert(node_id.clone(), node);
        self.current_node_id = Some(node_id.clone());
        node_id
    }

    pub fn add_edge(&mut self, from: impl Into<String>, to: impl Into<String>, edge_type: EdgeType) {
        let from_s = from.into();
        let to_s = to.into();
        if !self.nodes.contains_key(&from_s) || !self.nodes.contains_key(&to_s) {
            return;
        }
        if from_s == to_s {
            return;
        }
        self.edges.push(ExecutionEdge::new(from_s, to_s, edge_type));
    }

    pub fn get_children(&self, node_id: &str) -> Vec<&ExecutionNode> {
        let mut children: Vec<&ExecutionNode> = self
            .nodes
            .values()
            .filter(|n| n.parent_node_id.as_deref() == Some(node_id))
            .collect();
        children.sort_by_key(|n| n.timestamp_sequence);
        children
    }

    pub fn get_path(&self) -> Vec<&ExecutionNode> {
        let mut path = Vec::new();
        if self.root_node_id.is_empty() {
            return path;
        }
        let mut current = Some(self.root_node_id.as_str());
        while let Some(id) = current {
            if let Some(node) = self.nodes.get(id) {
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

    pub fn replay(&self) -> Vec<ExecutionNode> {
        let mut sorted: Vec<&ExecutionNode> = self.nodes.values().collect();
        sorted.sort_by_key(|n| n.timestamp_sequence);
        sorted.into_iter().cloned().collect()
    }

    pub fn increment_iteration(&mut self) -> bool {
        self.iteration_count += 1;
        self.iteration_count < self.max_iterations
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_node_creates_node() {
        let mut graph = ExecutionGraph::new();
        let payload = NodePayload::ModelIntent(ModelIntentPayload {
            query: "hello".into(),
            reasoning_depth: 3,
            tool_support: false,
        });
        let id = graph.add_node(None, payload);
        assert_eq!(graph.node_count(), 1);
        assert!(graph.nodes.contains_key(&id));
    }

    #[test]
    fn test_add_node_with_parent() {
        let mut graph = ExecutionGraph::new();
        let parent = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "parent".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let child = graph.add_node(Some(&parent), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "search".into(),
            args: "query".into(),
        }));
        let child_node = graph.nodes.get(&child).unwrap();
        assert_eq!(child_node.parent_node_id, Some(parent.clone()));
        assert_eq!(child_node.depth, 1);
    }

    #[test]
    fn test_get_children() {
        let mut graph = ExecutionGraph::new();
        let parent = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "p".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let c1 = graph.add_node(Some(&parent), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "a".into(),
            args: "".into(),
        }));
        let c2 = graph.add_node(Some(&parent), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "b".into(),
            args: "".into(),
        }));
        let children = graph.get_children(&parent);
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].node_id, c1);
        assert_eq!(children[1].node_id, c2);
    }

    #[test]
    fn test_get_path() {
        let mut graph = ExecutionGraph::new();
        let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "root".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let n2 = graph.add_node(Some(&n1), NodePayload::ProviderRequest(ProviderRequestPayload {
            query: "q".into(),
            provider_id: "p".into(),
            tier: "light".into(),
        }));
        let n3 = graph.add_node(Some(&n2), NodePayload::ProviderResponse(ProviderResponsePayload {
            content: "ok".into(),
            provider_id: "p".into(),
        }));
        let path = graph.get_path();
        assert_eq!(path.len(), 3);
        assert_eq!(path[0].node_id, n1);
        assert_eq!(path[1].node_id, n2);
        assert_eq!(path[2].node_id, n3);
    }

    #[test]
    fn test_replay_returns_sorted_nodes() {
        let mut graph = ExecutionGraph::new();
        graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "a".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "b".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let replayed = graph.replay();
        assert_eq!(replayed.len(), 2);
        assert!(replayed[0].timestamp_sequence < replayed[1].timestamp_sequence);
    }

    #[test]
    fn test_replay_equivalence() {
        let mut graph = ExecutionGraph::new();
        graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "q1".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        graph.add_node(None, NodePayload::ToolCall(ToolCallPayload {
            tool_name: "t1".into(),
            args: "x".into(),
        }));
        let replayed = graph.replay();
        assert_eq!(replayed.len(), graph.node_count());
        for node in &replayed {
            assert!(graph.nodes.contains_key(&node.node_id));
        }
    }

    #[test]
    fn test_increment_iteration() {
        let mut graph = ExecutionGraph::new();
        graph.max_iterations = 3;
        assert!(graph.increment_iteration());
        assert!(graph.increment_iteration());
        assert!(!graph.increment_iteration());
        assert_eq!(graph.iteration_count, 3);
    }

    #[test]
    fn test_add_edge() {
        let mut graph = ExecutionGraph::new();
        let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "a".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        let n2 = graph.add_node(Some(&n1), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "t".into(),
            args: "".into(),
        }));
        graph.add_edge(&n1, &n2, EdgeType::Triggers);
        assert_eq!(graph.edge_count(), 1);
        assert_eq!(graph.edges[0].from_node_id, n1);
        assert_eq!(graph.edges[0].to_node_id, n2);
    }

    #[test]
    fn test_100_run_graph_equality() {
        let mut reference = ExecutionGraph::new();
        let p = reference.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "root".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        reference.add_node(Some(&p), NodePayload::ToolCall(ToolCallPayload {
            tool_name: "search".into(),
            args: "q".into(),
        }));

        for _ in 0..100 {
            let mut graph = ExecutionGraph::new();
            let p = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
                query: "root".into(),
                reasoning_depth: 3,
                tool_support: false,
            }));
            graph.add_node(Some(&p), NodePayload::ToolCall(ToolCallPayload {
                tool_name: "search".into(),
                args: "q".into(),
            }));
            assert_eq!(graph.node_count(), reference.node_count());
            for (id, node) in &reference.nodes {
                assert_eq!(graph.nodes.get(id), Some(node));
            }
        }
    }

    #[test]
    fn test_100_run_node_ordering() {
        for _ in 0..100 {
            let mut graph = ExecutionGraph::new();
            let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
                query: "q".into(),
                reasoning_depth: 3,
                tool_support: false,
            }));
            let n2 = graph.add_node(Some(&n1), NodePayload::ProviderRequest(ProviderRequestPayload {
                query: "q".into(),
                provider_id: "p".into(),
                tier: "light".into(),
            }));
            let children = graph.get_children(&n1);
            assert_eq!(children.len(), 1);
            assert_eq!(children[0].node_id, n2);
        }
    }

    #[test]
    fn test_add_edge_missing_nodes_silently_ignored() {
        let mut graph = ExecutionGraph::new();
        let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "a".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        graph.add_edge("nonexistent_from", &n1, EdgeType::Triggers);
        assert_eq!(graph.edge_count(), 0);
        graph.add_edge(&n1, "nonexistent_to", EdgeType::Triggers);
        assert_eq!(graph.edge_count(), 0);
        graph.add_edge("nonexistent_from", "nonexistent_to", EdgeType::Triggers);
        assert_eq!(graph.edge_count(), 0);
    }

    #[test]
    fn test_add_edge_self_loop_silently_ignored() {
        let mut graph = ExecutionGraph::new();
        let n1 = graph.add_node(None, NodePayload::ModelIntent(ModelIntentPayload {
            query: "a".into(),
            reasoning_depth: 3,
            tool_support: false,
        }));
        graph.add_edge(&n1, &n1, EdgeType::Triggers);
        assert_eq!(graph.edge_count(), 0);
    }
}
