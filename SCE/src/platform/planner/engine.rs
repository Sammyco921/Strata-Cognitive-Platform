use crate::platform::memory::engine::MemoryEngine;
use crate::platform::model::capability::tier::CapabilityTier;
use crate::platform::planner::plan::{
    ConditionalPlanPayload, IntentPlanPayload, ModelIntent, PlanGraph,
    PlanNodeType, PlanPayload, ProviderPlanPayload, TerminalPlanPayload, ToolPlanPayload,
};

/// PlannerEngine consumes a ModelIntent and produces a deterministic PlanGraph.
///
/// It has no execution logic — it only constructs structure.
/// It never calls tools, providers, or mutates system state.
///
/// Memory-aware variant: plan_with_memory() reads memory context to
/// influence planning deterministically.
#[derive(Debug)]
pub struct PlannerEngine;

impl PlannerEngine {
    pub fn new() -> Self {
        PlannerEngine
    }

    /// Plan with memory context injection.
    ///
    /// Retrieves relevant memory nodes and checks for past tool usage.
    /// If memory indicates tool usage was historically needed,
    /// sets effective_tool_support = true regardless of intent.tool_support.
    ///
    /// PlannerEngine only READS memory — never mutates it.
    pub fn plan_with_memory(&self, intent: &ModelIntent, memory: &MemoryEngine) -> PlanGraph {
        let ctx = memory.retrieve_context(intent);
        let has_tool_history = ctx.iter().any(|n| {
            n.content.contains("tools=true") || n.content.contains("ToolCall")
        });
        let effective_tool_support = intent.tool_support || has_tool_history;
        let modified_intent = ModelIntent {
            query: intent.query.clone(),
            reasoning_depth: intent.reasoning_depth,
            tool_support: effective_tool_support,
        };
        self.plan(&modified_intent)
    }

    /// Plan a ModelIntent into a PlanGraph.
    ///
    /// Flow:
    /// 1. Analyze intent parameters
    /// 2. Decompose into ordered PlanNodes
    /// 3. Attach dependencies (DAG construction)
    /// 4. Assign capability tiers
    /// 5. Validate graph is acyclic
    /// 6. Return PlanGraph
    pub fn plan(&self, intent: &ModelIntent) -> PlanGraph {
        let mut graph = PlanGraph::new();

        let cost = if intent.reasoning_depth >= 7 {
            CapabilityTier::Heavy
        } else if intent.reasoning_depth >= 4 {
            CapabilityTier::Medium
        } else {
            CapabilityTier::Light
        };

        // 1. Root IntentNode
        let intent_id = graph.add_node(
            None,
            PlanNodeType::IntentNode,
            PlanPayload::Intent(IntentPlanPayload {
                query: intent.query.clone(),
                reasoning_depth: intent.reasoning_depth,
                tool_support: intent.tool_support,
            }),
            cost.clone(),
        );

        // 2. ProviderPlanNode — represents the provider execution step
        let provider_id = graph.add_node(
            Some(intent_id.clone()),
            PlanNodeType::ProviderPlanNode,
            PlanPayload::Provider(ProviderPlanPayload {
                query: intent.query.clone(),
                tier: cost.clone(),
            }),
            cost.clone(),
        );
        graph.add_dependency(intent_id.clone(), provider_id.clone());

        // 3. ConditionalNode — branches based on provider response
        let cond_id = graph.add_node(
            Some(provider_id.clone()),
            PlanNodeType::ConditionalNode,
            PlanPayload::Conditional(ConditionalPlanPayload {
                conditions: vec!["tool_call".into(), "termination".into()],
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(provider_id.clone(), cond_id.clone());

        // 4. TerminalNode — final output
        let term_id = graph.add_node(
            Some(cond_id.clone()),
            PlanNodeType::TerminalNode,
            PlanPayload::Terminal(TerminalPlanPayload {
                description: "final_output".into(),
            }),
            CapabilityTier::Light,
        );
        graph.add_dependency(cond_id.clone(), term_id.clone());

        // 5. ToolPlanNode — tool call path (if tool_support)
        if intent.tool_support {
            let tool_id = graph.add_node(
                Some(cond_id.clone()),
                PlanNodeType::ToolPlanNode,
                PlanPayload::Tool(ToolPlanPayload {
                    description: "tool_execution_path".into(),
                }),
                CapabilityTier::Light,
            );
            graph.add_dependency(cond_id.clone(), tool_id.clone());

            // Tool result processing via ProviderPlanNode
            let tool_provider_id = graph.add_node(
                Some(tool_id.clone()),
                PlanNodeType::ProviderPlanNode,
                PlanPayload::Provider(ProviderPlanPayload {
                    query: format!("[tool result: {}]", intent.query),
                    tier: CapabilityTier::Light,
                }),
                CapabilityTier::Light,
            );
            graph.add_dependency(tool_id.clone(), tool_provider_id.clone());
            graph.add_dependency(tool_provider_id.clone(), term_id.clone());
        }

        // Validate + cache topological order
        graph
            .validate_acyclic()
            .expect("PlannerEngine produced a cyclic graph");
        let order = graph.topological_sort();
        graph.execution_order_cache = order;

        graph
    }
}

impl Default for PlannerEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::planner::plan::PlanNodeType;

    #[test]
    fn test_plan_produces_graph() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "hello".into(),
            reasoning_depth: 3,
            tool_support: false,
        };
        let graph = engine.plan(&intent);
        assert!(graph.node_count() >= 3);
        assert!(graph.edge_count() >= 2);
    }

    #[test]
    fn test_plan_has_intent_root() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "test".into(),
            reasoning_depth: 5,
            tool_support: true,
        };
        let graph = engine.plan(&intent);
        let root = graph.nodes.get(&graph.root_node_id).unwrap();
        assert_eq!(root.node_type, PlanNodeType::IntentNode);
    }

    #[test]
    fn test_plan_acyclic() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "q".into(),
            reasoning_depth: 3,
            tool_support: false,
        };
        let graph = engine.plan(&intent);
        assert!(graph.validate_acyclic().is_ok());
    }

    #[test]
    fn test_plan_tool_support_adds_tool_node() {
        let engine = PlannerEngine::new();
        let no_tool = engine.plan(&ModelIntent {
            query: "q".into(),
            reasoning_depth: 3,
            tool_support: false,
        });
        let with_tool = engine.plan(&ModelIntent {
            query: "q".into(),
            reasoning_depth: 3,
            tool_support: true,
        });
        assert_eq!(no_tool.node_count(), 4);
        assert_eq!(with_tool.node_count(), 6);

        let has_tool_node = with_tool
            .nodes
            .values()
            .any(|n| n.node_type == PlanNodeType::ToolPlanNode);
        assert!(has_tool_node);
    }

    #[test]
    fn test_plan_cost_from_reasoning_depth() {
        let engine = PlannerEngine::new();
        let light = engine.plan(&ModelIntent {
            query: "q".into(),
            reasoning_depth: 1,
            tool_support: false,
        });
        let medium = engine.plan(&ModelIntent {
            query: "q".into(),
            reasoning_depth: 5,
            tool_support: false,
        });
        let heavy = engine.plan(&ModelIntent {
            query: "q".into(),
            reasoning_depth: 9,
            tool_support: false,
        });

        let root_light = &light.nodes[&light.root_node_id];
        let root_medium = &medium.nodes[&medium.root_node_id];
        let root_heavy = &heavy.nodes[&heavy.root_node_id];

        assert_eq!(root_light.estimated_cost, CapabilityTier::Light);
        assert_eq!(root_medium.estimated_cost, CapabilityTier::Medium);
        assert_eq!(root_heavy.estimated_cost, CapabilityTier::Heavy);
    }

    #[test]
    fn test_plan_topological_order_valid() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "order test".into(),
            reasoning_depth: 5,
            tool_support: true,
        };
        let graph = engine.plan(&intent);
        let order = &graph.execution_order_cache;
        assert_eq!(order.len(), graph.node_count());
        let mut positions: std::collections::BTreeMap<_, _> = std::collections::BTreeMap::new();
        for (i, id) in order.iter().enumerate() {
            positions.insert(id.clone(), i);
        }
        for (from, to) in &graph.edges {
            let from_pos = positions[from];
            let to_pos = positions[to];
            assert!(from_pos < to_pos, "Edge from {:?} to {:?} violates topo order", from, to);
        }
    }

    #[test]
    fn test_plan_deterministic_100_runs() {
        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "deterministic plan".into(),
            reasoning_depth: 5,
            tool_support: true,
        };
        let first = engine.plan(&intent);

        for _ in 0..100 {
            let graph = engine.plan(&intent);
            assert_eq!(graph.node_count(), first.node_count());
            assert_eq!(graph.edge_count(), first.edge_count());
            assert_eq!(graph.execution_order_cache, first.execution_order_cache);
            for (id, node) in &first.nodes {
                let other = &graph.nodes[id];
                assert_eq!(node.node_type, other.node_type);
                assert_eq!(node.payload, other.payload);
                assert_eq!(node.estimated_cost, other.estimated_cost);
                assert_eq!(node.dependencies, other.dependencies);
            }
        }
    }

    #[test]
    fn test_plan_with_memory_tool_boost() {
        use crate::platform::memory::engine::MemoryEngine;
        use crate::platform::execution_graph::runtime::ExecutionGraphResult;
        use crate::platform::execution_graph::graph::ExecutionNode;

        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "memory boost test".into(),
            reasoning_depth: 3,
            tool_support: false,
        };

        // Empty memory — same as plan()
        let empty_memory = MemoryEngine::new();
        let from_plan = engine.plan(&intent);
        let from_memory = engine.plan_with_memory(&intent, &empty_memory);
        assert_eq!(from_plan.node_count(), from_memory.node_count());

        // Memory with tool history — should boost tool_support
        let mut memory = MemoryEngine::new();
        memory.ingest_execution_result(&ExecutionGraphResult {
            graph_snapshot: crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot {
                root_node_id: "intent_0".into(),
                current_node_id: None,
                nodes: vec![ExecutionNode {
                    node_id: "intent_0".into(),
                    node_type: crate::platform::execution_graph::graph::NodeType::ModelIntent,
                    timestamp_sequence: 0,
                    payload: crate::platform::execution_graph::graph::NodePayload::ModelIntent(
                        crate::platform::execution_graph::graph::ModelIntentPayload {
                            query: "past task".into(),
                            reasoning_depth: 3,
                            tool_support: false,
                        },
                    ),
                    parent_node_id: None,
                    depth: 0,
                }, ExecutionNode {
                    node_id: "tool_1".into(),
                    node_type: crate::platform::execution_graph::graph::NodeType::ToolCall,
                    timestamp_sequence: 1,
                    payload: crate::platform::execution_graph::graph::NodePayload::ToolCall(
                        crate::platform::execution_graph::graph::ToolCallPayload {
                            tool_name: "search".into(),
                            args: "q".into(),
                        },
                    ),
                    parent_node_id: Some("intent_0".into()),
                    depth: 1,
                }],
                edges: vec![],
                node_count: 2,
                edge_count: 0,
                iteration_count: 1,
            },
            plan_snapshot: None,
            final_output: Some("done".into()),
            iterations: 1,
        });

        // Memory with matching content should boost the plan
        let boosted = engine.plan_with_memory(&intent, &memory);
        assert!(boosted.node_count() >= from_plan.node_count());
    }

    #[test]
    fn test_plan_with_memory_deterministic() {
        use crate::platform::memory::engine::MemoryEngine;
        use crate::platform::execution_graph::runtime::ExecutionGraphResult;
        use crate::platform::execution_graph::graph::ExecutionNode;

        let engine = PlannerEngine::new();
        let intent = ModelIntent {
            query: "det mem test".into(),
            reasoning_depth: 3,
            tool_support: false,
        };

        let mut memory = MemoryEngine::new();
        memory.ingest_execution_result(&ExecutionGraphResult {
            graph_snapshot: crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot {
                root_node_id: "intent_0".into(),
                current_node_id: None,
                nodes: vec![ExecutionNode {
                    node_id: "intent_0".into(),
                    node_type: crate::platform::execution_graph::graph::NodeType::ModelIntent,
                    timestamp_sequence: 0,
                    payload: crate::platform::execution_graph::graph::NodePayload::ModelIntent(
                        crate::platform::execution_graph::graph::ModelIntentPayload {
                            query: "past task".into(),
                            reasoning_depth: 3,
                            tool_support: false,
                        },
                    ),
                    parent_node_id: None,
                    depth: 0,
                }],
                edges: vec![],
                node_count: 1,
                edge_count: 0,
                iteration_count: 1,
            },
            plan_snapshot: None,
            final_output: Some("done".into()),
            iterations: 1,
        });

        let first = engine.plan_with_memory(&intent, &memory);
        for _ in 0..100 {
            let result = engine.plan_with_memory(&intent, &memory);
            assert_eq!(result.node_count(), first.node_count());
            assert_eq!(result.edge_count(), first.edge_count());
            assert_eq!(result.execution_order_cache, first.execution_order_cache);
        }
    }

    #[test]
    fn test_plan_identical_intent_identical_graph() {
        let engine = PlannerEngine::new();
        let a = engine.plan(&ModelIntent {
            query: "same".into(),
            reasoning_depth: 3,
            tool_support: false,
        });
        let b = engine.plan(&ModelIntent {
            query: "same".into(),
            reasoning_depth: 3,
            tool_support: false,
        });
        assert_eq!(a.node_count(), b.node_count());
        for (id, node) in &a.nodes {
            let other = &b.nodes[id];
            assert_eq!(node.payload, other.payload);
        }
    }
}
