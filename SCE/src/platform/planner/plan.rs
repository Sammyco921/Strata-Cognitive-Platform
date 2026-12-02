use crate::platform::model::capability::tier::CapabilityTier;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type NodeId = String;

/// Structured intent fragment produced by ModelEngine
/// and consumed by PlannerEngine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelIntent {
    pub query: String,
    pub reasoning_depth: u8,
    pub tool_support: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanNodeType {
    IntentNode,
    ToolPlanNode,
    ProviderPlanNode,
    ConditionalNode,
    TerminalNode,
}

impl PlanNodeType {
    pub fn short(&self) -> &'static str {
        match self {
            PlanNodeType::IntentNode => "intent",
            PlanNodeType::ToolPlanNode => "tool",
            PlanNodeType::ProviderPlanNode => "provider",
            PlanNodeType::ConditionalNode => "cond",
            PlanNodeType::TerminalNode => "term",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentPlanPayload {
    pub query: String,
    pub reasoning_depth: u8,
    pub tool_support: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolPlanPayload {
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderPlanPayload {
    pub query: String,
    pub tier: CapabilityTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionalPlanPayload {
    pub conditions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalPlanPayload {
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanPayload {
    Intent(IntentPlanPayload),
    Tool(ToolPlanPayload),
    Provider(ProviderPlanPayload),
    Conditional(ConditionalPlanPayload),
    Terminal(TerminalPlanPayload),
}

impl PlanPayload {
    pub fn node_type(&self) -> PlanNodeType {
        match self {
            PlanPayload::Intent(_) => PlanNodeType::IntentNode,
            PlanPayload::Tool(_) => PlanNodeType::ToolPlanNode,
            PlanPayload::Provider(_) => PlanNodeType::ProviderPlanNode,
            PlanPayload::Conditional(_) => PlanNodeType::ConditionalNode,
            PlanPayload::Terminal(_) => PlanNodeType::TerminalNode,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanNode {
    pub node_id: NodeId,
    pub node_type: PlanNodeType,
    pub parent_node_id: Option<NodeId>,
    pub dependencies: Vec<NodeId>,
    pub payload: PlanPayload,
    pub estimated_cost: CapabilityTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanGraph {
    pub nodes: BTreeMap<NodeId, PlanNode>,
    pub edges: Vec<(NodeId, NodeId)>,
    pub root_node_id: NodeId,
    pub execution_order_cache: Vec<NodeId>,
    sequence_counter: u64,
}

impl PlanGraph {
    pub fn new() -> Self {
        PlanGraph {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            root_node_id: String::new(),
            execution_order_cache: Vec::new(),
            sequence_counter: 0,
        }
    }

    fn make_node_id(seq: u64, node_type: &PlanNodeType) -> NodeId {
        format!("plan_{}_{}", node_type.short(), seq)
    }

    pub fn add_node(
        &mut self,
        parent_id: Option<NodeId>,
        node_type: PlanNodeType,
        payload: PlanPayload,
        estimated_cost: CapabilityTier,
    ) -> NodeId {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;
        let node_id = Self::make_node_id(seq, &node_type);

        let node = PlanNode {
            node_id: node_id.clone(),
            node_type,
            parent_node_id: parent_id,
            dependencies: Vec::new(),
            payload,
            estimated_cost,
        };

        if self.root_node_id.is_empty() {
            self.root_node_id = node_id.clone();
        }

        self.nodes.insert(node_id.clone(), node);
        node_id
    }

    pub fn add_dependency(&mut self, from: NodeId, to: NodeId) {
        if let Some(node) = self.nodes.get_mut(&to) {
            node.dependencies.push(from.clone());
        }
        self.edges.push((from, to));
    }

    pub fn topological_sort(&self) -> Vec<NodeId> {
        let mut in_degree: BTreeMap<&NodeId, usize> =
            self.nodes.keys().map(|k| (k, 0usize)).collect();

        for (_, to) in &self.edges {
            if let Some(deg) = in_degree.get_mut(to) {
                *deg += 1;
            }
        }

        let mut queue: Vec<&NodeId> = in_degree
            .iter()
            .filter(|(_, &deg)| deg == 0)
            .map(|(id, _)| *id)
            .collect();
        queue.sort();

        let mut sorted = Vec::new();
        while !queue.is_empty() {
            let node = queue.remove(0);
            sorted.push(node.clone());
            for (from_node, to) in &self.edges {
                if *from_node == *node {
                    if let Some(deg) = in_degree.get_mut(to) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push(to);
                            queue.sort();
                        }
                    }
                }
            }
        }

        sorted
    }

    pub fn validate_acyclic(&self) -> Result<(), String> {
        let sorted = self.topological_sort();
        if sorted.len() != self.nodes.len() {
            return Err(format!(
                "Graph contains a cycle: sorted {} of {} nodes",
                sorted.len(),
                self.nodes.len()
            ));
        }
        Ok(())
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn get_children(&self, node_id: &str) -> Vec<&PlanNode> {
        let mut children: Vec<&PlanNode> = self
            .nodes
            .values()
            .filter(|n| n.parent_node_id.as_deref() == Some(node_id))
            .collect();
        children.sort_by_key(|n| n.node_id.clone());
        children
    }
}

impl Default for PlanGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_node() {
        let mut graph = PlanGraph::new();
        let id = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "hello".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        assert_eq!(graph.node_count(), 1);
        assert!(graph.nodes.contains_key(&id));
    }

    #[test]
    fn test_add_dependency() {
        let mut graph = PlanGraph::new();
        let root = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "root".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        let child = graph.add_node(Some(root.clone()), PlanNodeType::ProviderPlanNode,
            PlanPayload::Provider(ProviderPlanPayload {
                query: "child".into(),
                tier: CapabilityTier::Light,
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(root.clone(), child.clone());
        assert_eq!(graph.edge_count(), 1);
        assert_eq!(graph.nodes[&child].dependencies, vec![root]);
    }

    #[test]
    fn test_topological_sort_linear() {
        let mut graph = PlanGraph::new();
        let n1 = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "q".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        let n2 = graph.add_node(Some(n1.clone()), PlanNodeType::ProviderPlanNode,
            PlanPayload::Provider(ProviderPlanPayload {
                query: "q".into(),
                tier: CapabilityTier::Light,
            }),
            CapabilityTier::Light,
        );
        let n3 = graph.add_node(Some(n2.clone()), PlanNodeType::TerminalNode,
            PlanPayload::Terminal(TerminalPlanPayload {
                description: "done".into(),
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(n1.clone(), n2.clone());
        graph.add_dependency(n2.clone(), n3.clone());
        let sorted = graph.topological_sort();
        assert_eq!(sorted.len(), 3);
        assert_eq!(sorted[0], n1);
        assert_eq!(sorted[1], n2);
        assert_eq!(sorted[2], n3);
    }

    #[test]
    fn test_validate_acyclic() {
        let mut graph = PlanGraph::new();
        let n1 = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "q".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        let n2 = graph.add_node(Some(n1.clone()), PlanNodeType::TerminalNode,
            PlanPayload::Terminal(TerminalPlanPayload {
                description: "done".into(),
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(n1.clone(), n2.clone());
        assert!(graph.validate_acyclic().is_ok());
    }

    #[test]
    fn test_get_children() {
        let mut graph = PlanGraph::new();
        let parent = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "p".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        let c1 = graph.add_node(Some(parent.clone()), PlanNodeType::ConditionalNode,
            PlanPayload::Conditional(ConditionalPlanPayload {
                conditions: vec!["a".into()],
            }),
            CapabilityTier::Light,
        );
        let children = graph.get_children(&parent);
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].node_id, c1);
    }

    #[test]
    fn test_root_node_id_set_on_first_add() {
        let mut graph = PlanGraph::new();
        let id = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "root".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        assert_eq!(graph.root_node_id, id);
    }

    #[test]
    fn test_deterministic_100_runs() {
        let mut reference = PlanGraph::new();
        let r = reference.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "test".into(),
                reasoning_depth: 5,
                tool_support: true,
            }),
            CapabilityTier::Medium,
        );
        let p = reference.add_node(Some(r.clone()), PlanNodeType::ProviderPlanNode,
            PlanPayload::Provider(ProviderPlanPayload {
                query: "test".into(),
                tier: CapabilityTier::Medium,
            }),
            CapabilityTier::Medium,
        );
        reference.add_dependency(r.clone(), p.clone());
        let c = reference.add_node(Some(p.clone()), PlanNodeType::ConditionalNode,
            PlanPayload::Conditional(ConditionalPlanPayload {
                conditions: vec!["tool_call".into(), "termination".into()],
            }),
            CapabilityTier::Light,
        );
        reference.add_dependency(p.clone(), c.clone());
        let t = reference.add_node(Some(c.clone()), PlanNodeType::TerminalNode,
            PlanPayload::Terminal(TerminalPlanPayload {
                description: "final_output".into(),
            }),
            CapabilityTier::Light,
        );
        reference.add_dependency(c.clone(), t.clone());
        reference.topological_sort();

        for _ in 0..100 {
            let mut graph = PlanGraph::new();
            let r = graph.add_node(None, PlanNodeType::IntentNode,
                PlanPayload::Intent(IntentPlanPayload {
                    query: "test".into(),
                    reasoning_depth: 5,
                    tool_support: true,
                }),
                CapabilityTier::Medium,
            );
            let p = graph.add_node(Some(r.clone()), PlanNodeType::ProviderPlanNode,
                PlanPayload::Provider(ProviderPlanPayload {
                    query: "test".into(),
                    tier: CapabilityTier::Medium,
                }),
                CapabilityTier::Medium,
            );
            graph.add_dependency(r.clone(), p.clone());
            let c = graph.add_node(Some(p.clone()), PlanNodeType::ConditionalNode,
                PlanPayload::Conditional(ConditionalPlanPayload {
                    conditions: vec!["tool_call".into(), "termination".into()],
                }),
                CapabilityTier::Light,
            );
            graph.add_dependency(p.clone(), c.clone());
            let t = graph.add_node(Some(c.clone()), PlanNodeType::TerminalNode,
                PlanPayload::Terminal(TerminalPlanPayload {
                    description: "final_output".into(),
                }),
                CapabilityTier::Light,
            );
            graph.add_dependency(c.clone(), t.clone());
            graph.topological_sort();

            assert_eq!(graph.node_count(), reference.node_count());
            for (id, node) in &reference.nodes {
                let other = &graph.nodes[id];
                assert_eq!(node.node_type, other.node_type);
                assert_eq!(node.payload, other.payload);
                assert_eq!(node.estimated_cost, other.estimated_cost);
            }
        }
    }

    #[test]
    fn test_topological_order_stable() {
        let mut graph = PlanGraph::new();
        let n1 = graph.add_node(None, PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: "a".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            CapabilityTier::Light,
        );
        let n2 = graph.add_node(Some(n1.clone()), PlanNodeType::ProviderPlanNode,
            PlanPayload::Provider(ProviderPlanPayload {
                query: "a".into(),
                tier: CapabilityTier::Light,
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(n1.clone(), n2.clone());

        let order1 = graph.topological_sort();
        let order2 = graph.topological_sort();
        assert_eq!(order1, order2);

        for _ in 0..100 {
            assert_eq!(graph.topological_sort(), order1);
        }
    }
}
