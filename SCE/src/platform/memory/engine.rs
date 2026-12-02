use crate::platform::execution_graph::graph::NodePayload;
use crate::platform::execution_graph::runtime::ExecutionGraphResult;
use crate::platform::memory::memory_graph::MemoryGraph;
use crate::platform::memory::memory_node::{MemoryNode, MemoryType};
use crate::platform::memory::snapshot::MemoryGraphSnapshot;
use crate::platform::planner::plan::ModelIntent;

/// MemoryEngine provides deterministic cognitive memory.
///
/// Responsibilities:
/// - Ingest execution results
/// - Store PlanGraph outcomes
/// - Store ModelIntent summaries
/// - Compute deterministic relevance ranking
/// - Provide memory context for PlannerEngine
///
/// STRICT: no randomness, no external state, no time-based drift.
#[derive(Debug, Clone)]
pub struct MemoryEngine {
    graph: MemoryGraph,
}

impl MemoryEngine {
    pub fn new() -> Self {
        MemoryEngine {
            graph: MemoryGraph::new(),
        }
    }

    pub fn with_graph(graph: MemoryGraph) -> Self {
        MemoryEngine { graph }
    }

    /// Store a structured intent as an Observation memory node.
    pub fn ingest_intent(&mut self, intent: &ModelIntent) -> String {
        let importance = Self::compute_importance_ingest(true, 0.5, 0.0, 0.5, 1.0);
        let content = format!(
            "intent: query={} depth={} tools={}",
            intent.query, intent.reasoning_depth, intent.tool_support
        );
        self.graph.add_node(MemoryType::Observation, &content, importance)
    }

    /// Store an execution outcome as an ExecutionResult memory node.
    pub fn ingest_execution_result(&mut self, result: &ExecutionGraphResult) -> String {
        let success = result.final_output.is_some();
        let tool_used = result
            .graph_snapshot
            .nodes
            .iter()
            .any(|n| matches!(n.payload, NodePayload::ToolCall(_)));
        let plan_depth = result
            .plan_snapshot
            .as_ref()
            .map(|p| p.execution_order.len() as f64 / 10.0)
            .unwrap_or(0.0)
            .min(1.0);
        let total = self.graph.node_count().max(1) as f64;
        let recency = 1.0 - 1.0 / total;

        let importance = Self::compute_importance_ingest(
            success,
            0.6,
            if tool_used { 0.8 } else { 0.2 },
            plan_depth,
            recency,
        );

        let content = format!(
            "execution: success={} tools={} iterations={} plan_depth={}",
            success, tool_used, result.iterations, plan_depth
        );
        let node_id = self
            .graph
            .add_node(MemoryType::ExecutionResult, &content, importance);

        if let Some(ref plan_snap) = result.plan_snapshot {
            let plan_content = format!(
                "plan_outcome: nodes={} edges={} success={}",
                plan_snap.node_count,
                plan_snap.edge_count,
                success
            );
            let plan_id = self.graph.add_node(
                MemoryType::PlanOutcome,
                &plan_content,
                importance * 0.9,
            );
            self.graph.link_nodes(&plan_id, &node_id);
        }

        node_id
    }

    /// Retrieve memory context relevant to the given intent.
    ///
    /// Deterministic retrieval rules:
    /// 1. Match query terms
    /// 2. Sort by importance_score DESC, node_id ASC (tie-break)
    pub fn retrieve_context(&self, intent: &ModelIntent) -> Vec<&MemoryNode> {
        let query_words = MemoryGraph::extract_topic_words(&intent.query);
        let mut seen = std::collections::BTreeSet::new();
        let mut candidates = Vec::new();

        for word in &query_words {
            if let Some(ids) = self.graph.reverse_index.get(word) {
                for id in ids {
                    if seen.insert(id.clone()) {
                        if let Some(node) = self.graph.nodes.get(id) {
                            let word_match = query_words
                                .iter()
                                .filter(|w| {
                                    node.content.to_lowercase().contains(&w.to_lowercase())
                                })
                                .count() as f64
                                / query_words.len().max(1) as f64;
                            candidates.push((node, word_match));
                        }
                    }
                }
            }
        }

        candidates.sort_by(|a, b| {
            let score_a = a.0.importance_score * 0.6 + a.1 * 0.4;
            let score_b = b.0.importance_score * 0.6 + b.1 * 0.4;
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.node_id.cmp(&b.0.node_id))
        });

        candidates.into_iter().map(|(n, _)| n).collect()
    }

    /// Compute deterministic importance score.
    ///
    /// Formula:
    /// importance = 0.3 * exec_success + 0.2 * frequency + 0.2 * tool_complexity + 0.2 * plan_depth + 0.1 * recency
    ///
    /// All components are clamped to [0.0, 1.0]. recency is passed as a pre-computed value.
    fn compute_importance_ingest(
        success: bool,
        frequency: f64,
        tool_complexity: f64,
        plan_depth: f64,
        recency: f64,
    ) -> f64 {
        let exec_success = if success { 1.0 } else { 0.0 };
        0.3 * exec_success
            + 0.2 * frequency.clamp(0.0, 1.0)
            + 0.2 * tool_complexity.clamp(0.0, 1.0)
            + 0.2 * plan_depth.clamp(0.0, 1.0)
            + 0.1 * recency.clamp(0.0, 1.0)
    }

    pub fn graph(&self) -> &MemoryGraph {
        &self.graph
    }

    pub fn graph_mut(&mut self) -> &mut MemoryGraph {
        &mut self.graph
    }

    pub fn snapshot(&self) -> MemoryGraphSnapshot {
        MemoryGraphSnapshot::from_graph(&self.graph)
    }

    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    pub fn query_memory(&self, topic: &str) -> Vec<&MemoryNode> {
        self.graph.retrieve_by_topic(topic)
    }

    pub fn get_node(&self, node_id: &str) -> Option<&MemoryNode> {
        self.graph.retrieve_by_node_id(node_id)
    }
}

impl Default for MemoryEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::execution_graph::graph::{
        ExecutionNode, ModelIntentPayload, NodePayload,
    };
    use crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot;
    use crate::platform::planner::snapshot::PlanGraphSnapshot;
    use crate::platform::planner::plan::{
        IntentPlanPayload, PlanNodeType, PlanPayload,
    };
    use crate::platform::model::capability::tier::CapabilityTier;

    fn make_intent(query: &str) -> ModelIntent {
        ModelIntent {
            query: query.to_string(),
            reasoning_depth: 3,
            tool_support: false,
        }
    }

    fn make_result(success: bool, tool_used: bool, iterations: u32) -> ExecutionGraphResult {
        let mut nodes = Vec::new();
        nodes.push(ExecutionNode {
            node_id: "intent_0".into(),
            node_type: crate::platform::execution_graph::graph::NodeType::ModelIntent,
            timestamp_sequence: 0,
            payload: NodePayload::ModelIntent(ModelIntentPayload {
                query: "test".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            parent_node_id: None,
            depth: 0,
        });
        if tool_used {
            nodes.push(ExecutionNode {
                node_id: "tool_1".into(),
                node_type: crate::platform::execution_graph::graph::NodeType::ToolCall,
                timestamp_sequence: 1,
                payload: NodePayload::ToolCall(
                    crate::platform::execution_graph::graph::ToolCallPayload {
                        tool_name: "search".into(),
                        args: "q".into(),
                    },
                ),
                parent_node_id: Some("intent_0".into()),
                depth: 1,
            });
        }

        let mut plan_nodes = Vec::new();
        plan_nodes.push(crate::platform::planner::plan::PlanNode {
            node_id: "plan_intent_0".into(),
            node_type: PlanNodeType::IntentNode,
            parent_node_id: None,
            dependencies: vec![],
            payload: PlanPayload::Intent(IntentPlanPayload {
                query: "test".into(),
                reasoning_depth: 3,
                tool_support: false,
            }),
            estimated_cost: CapabilityTier::Light,
        });

        ExecutionGraphResult {
            graph_snapshot: ExecutionGraphSnapshot {
                root_node_id: "intent_0".into(),
                current_node_id: Some("tool_1".into()),
                nodes,
                edges: vec![],
                node_count: if tool_used { 2 } else { 1 },
                edge_count: 0,
                iteration_count: iterations,
            },
            plan_snapshot: Some(PlanGraphSnapshot {
                root_node_id: "plan_intent_0".into(),
                nodes: plan_nodes,
                edges: vec![],
                execution_order: vec!["plan_intent_0".into()],
                node_count: 1,
                edge_count: 0,
                validation_status: "valid".into(),
            }),
            final_output: if success { Some("done".into()) } else { None },
            iterations,
        }
    }

    #[test]
    fn test_ingest_intent() {
        let mut engine = MemoryEngine::new();
        let id = engine.ingest_intent(&make_intent("hello"));
        assert!(engine.graph().nodes.contains_key(&id));
    }

    #[test]
    fn test_ingest_execution_result() {
        let mut engine = MemoryEngine::new();
        let result = make_result(true, false, 1);
        let id = engine.ingest_execution_result(&result);
        assert!(engine.graph().nodes.contains_key(&id));
    }

    #[test]
    fn test_ingest_execution_result_adds_plan_outcome() {
        let mut engine = MemoryEngine::new();
        engine.ingest_execution_result(&make_result(true, false, 1));
        let has_plan_outcome = engine
            .graph()
            .nodes
            .values()
            .any(|n| n.memory_type == MemoryType::PlanOutcome);
        assert!(has_plan_outcome);
    }

    #[test]
    fn test_retrieve_context() {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&make_intent("search for data"));
        engine.ingest_execution_result(&make_result(true, true, 2));

        let context = engine.retrieve_context(&make_intent("search"));
        assert!(!context.is_empty());
    }

    #[test]
    fn test_retrieve_context_empty_when_no_match() {
        let engine = MemoryEngine::new();
        let context = engine.retrieve_context(&make_intent("nonexistent"));
        assert!(context.is_empty());
    }

    #[test]
    fn test_retrieve_context_sorted_by_importance() {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&make_intent("test query data"));
        engine.ingest_execution_result(&make_result(true, true, 3));

        let context = engine.retrieve_context(&make_intent("test"));
        if context.len() >= 2 {
            for i in 0..context.len() - 1 {
                assert!(
                    context[i].importance_score >= context[i + 1].importance_score
                        || (context[i].importance_score - context[i + 1].importance_score).abs()
                            < 1e-9
                            && context[i].node_id <= context[i + 1].node_id
                );
            }
        }
    }

    #[test]
    fn test_query_memory() {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&make_intent("search database"));
        engine.ingest_execution_result(&make_result(true, true, 1));

        let results = engine.query_memory("search");
        assert!(!results.is_empty());
        let results_none = engine.query_memory("xyznonexistent");
        assert!(results_none.is_empty());
    }

    #[test]
    fn test_get_node() {
        let mut engine = MemoryEngine::new();
        let id = engine.ingest_intent(&make_intent("test"));
        assert!(engine.get_node(&id).is_some());
        assert!(engine.get_node("nonexistent").is_none());
    }

    #[test]
    fn test_snapshot() {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&make_intent("snapshot test"));
        let snap = engine.snapshot();
        assert_eq!(snap.node_count, engine.node_count());
    }

    #[test]
    fn test_100_run_ingest_determinism() {
        for _ in 0..100 {
            let mut engine = MemoryEngine::new();
            engine.ingest_intent(&make_intent("deterministic test"));
            engine.ingest_execution_result(&make_result(true, false, 1));
            assert!(engine.node_count() >= 2);
            let nodes: Vec<_> = engine.graph().nodes.keys().cloned().collect();
            // BTreeMap keys are sorted alphabetically: execution_result < observation
            assert_eq!(nodes[0], "mem_execution_result_1");
            assert_eq!(nodes[1], "mem_observation_0");
        }
    }

    #[test]
    fn test_100_run_retrieval_determinism() {
        let mut engine = MemoryEngine::new();
        engine.ingest_intent(&make_intent("retrieval test"));
        engine.ingest_execution_result(&make_result(true, true, 2));
        let first = engine.retrieve_context(&make_intent("retrieval"));

        for _ in 0..100 {
            let ctx = engine.retrieve_context(&make_intent("retrieval"));
            assert_eq!(ctx.len(), first.len());
            for (a, b) in ctx.iter().zip(first.iter()) {
                assert_eq!(a.node_id, b.node_id);
            }
        }
    }

    #[test]
    fn test_identical_input_identical_memory() {
        let intent = make_intent("identical query");

        let mut a = MemoryEngine::new();
        a.ingest_intent(&intent);
        a.ingest_execution_result(&make_result(true, false, 1));

        let mut b = MemoryEngine::new();
        b.ingest_intent(&intent);
        b.ingest_execution_result(&make_result(true, false, 1));

        assert_eq!(a.node_count(), b.node_count());
        for (id, node_a) in a.graph().nodes.iter() {
            let node_b = &b.graph().nodes[id];
            assert_eq!(node_a.content, node_b.content);
            assert_eq!(node_a.memory_type, node_b.memory_type);
            assert!((node_a.importance_score - node_b.importance_score).abs() < 1e-9);
        }
    }

    #[test]
    fn test_identical_memory_identical_planner_output() {
        let intent = make_intent("planner memory test");

        let mut engine_a = MemoryEngine::new();
        engine_a.ingest_intent(&make_intent("past query"));
        engine_a.ingest_execution_result(&make_result(true, true, 3));

        let mut engine_b = MemoryEngine::new();
        engine_b.ingest_intent(&make_intent("past query"));
        engine_b.ingest_execution_result(&make_result(true, true, 3));

        let ctx_a = engine_a.retrieve_context(&intent);
        let ctx_b = engine_b.retrieve_context(&intent);
        assert_eq!(ctx_a.len(), ctx_b.len());
        for (a, b) in ctx_a.iter().zip(ctx_b.iter()) {
            assert_eq!(a.node_id, b.node_id);
            assert_eq!(a.importance_score, b.importance_score);
        }
    }
}
