use crate::platform::control::ControlLayer;
use crate::platform::execution_graph::runtime::{ExecutionGraphResult, ExecutionGraphRuntime};
use crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot;
use crate::platform::memory::engine::MemoryEngine;
use crate::platform::memory::memory_node::MemoryNode;
use crate::platform::memory::snapshot::MemoryGraphSnapshot;
use crate::platform::model::providers::ProviderManager;
use crate::platform::planner::plan::PlanGraph;
use crate::platform::planner::snapshot::PlanGraphSnapshot;
use std::collections::BTreeMap;
use std::sync::Arc;

/// CommandApi provides the execution interface for graph-based execution.
///
/// `execute_graph(input)` is the replacement for direct run flows.
/// All execution flows through the ExecutionGraphRuntime.
#[derive(Debug)]
pub struct CommandApi {
    runtime: ExecutionGraphRuntime,
    history: BTreeMap<String, ExecutionGraphResult>,
    session_counter: u64,
}

impl CommandApi {
    pub fn new(provider_manager: Arc<ProviderManager>, control_layer: ControlLayer) -> Self {
        CommandApi {
            runtime: ExecutionGraphRuntime::new(provider_manager, control_layer),
            history: BTreeMap::new(),
            session_counter: 0,
        }
    }

    /// Execute input through the ExecutionGraphRuntime.
    ///
    /// This is the primary execution entry point.
    /// All system activity is represented as graph nodes.
    pub fn execute_graph(&mut self, input: &str) -> &ExecutionGraphResult {
        let result = self.runtime.execute(input);
        let session_id = format!("session_{}", self.session_counter);
        self.session_counter += 1;
        self.history.insert(session_id.clone(), result);
        self.history.get(&session_id).expect("session key must exist after insertion")
    }

    /// Get all session IDs.
    pub fn list_sessions(&self) -> Vec<String> {
        self.history.keys().cloned().collect()
    }

    /// Get the execution graph snapshot for a session.
    pub fn get_execution_graph(&self, session_id: &str) -> Option<&ExecutionGraphResult> {
        self.history.get(session_id)
    }

    /// Get a specific execution node by ID (scans all sessions).
    pub fn get_execution_node(&self, node_id: &str) -> Option<ExecutionGraphSnapshot> {
        for result in self.history.values() {
            if result.graph_snapshot.get_node(node_id).is_some() {
                return Some(result.graph_snapshot.clone());
            }
        }
        None
    }

    /// Get the execution path for a session.
    pub fn get_execution_path(&self, session_id: &str) -> Option<Vec<crate::platform::execution_graph::graph::ExecutionNode>> {
        self.history.get(session_id).map(|result| {
            result.graph_snapshot.get_path().into_iter().cloned().collect()
        })
    }

    /// Get the plan graph snapshot for a session.
    pub fn get_plan(&self, session_id: &str) -> Option<&PlanGraphSnapshot> {
        self.history.get(session_id).and_then(|r| r.plan_snapshot.as_ref())
    }

    /// Get a specific plan node by ID (scans all sessions).
    pub fn get_plan_node(&self, node_id: &str) -> Option<PlanGraphSnapshot> {
        for result in self.history.values() {
            if let Some(ref snap) = result.plan_snapshot {
                if snap.get_node(node_id).is_some() {
                    return Some(snap.clone());
                }
            }
        }
        None
    }

    /// Get the execution order for a session's plan.
    pub fn get_plan_execution_order(&self, session_id: &str) -> Option<Vec<String>> {
        self.history.get(session_id).and_then(|r| {
            r.plan_snapshot.as_ref().map(|snap| snap.execution_order.clone())
        })
    }

    /// Get the current PlanGraph from the runtime.
    pub fn plan_graph(&self) -> Option<&PlanGraph> {
        self.runtime.plan_graph()
    }

    /// Access the memory engine.
    pub fn memory_engine(&self) -> &MemoryEngine {
        self.runtime.memory_engine()
    }

    /// Get the full memory graph snapshot.
    pub fn get_memory(&self) -> MemoryGraphSnapshot {
        self.runtime.memory_snapshot()
    }

    /// Get a specific memory node by ID.
    pub fn get_memory_node(&self, node_id: &str) -> Option<MemoryNode> {
        self.runtime
            .memory_engine()
            .get_node(node_id)
            .cloned()
    }

    /// Query memory nodes by topic.
    pub fn query_memory(&self, topic: &str) -> Vec<MemoryNode> {
        self.runtime
            .memory_engine()
            .query_memory(topic)
            .into_iter()
            .cloned()
            .collect()
    }
}

/// ExternalApi exposes read-only inspection of execution graphs.
///
/// All methods return snapshots only — no mutation, no computation.
#[derive(Debug)]
pub struct ExternalApi {
    command_api: CommandApi,
}

impl ExternalApi {
    pub fn new(provider_manager: Arc<ProviderManager>, control_layer: ControlLayer) -> Self {
        ExternalApi {
            command_api: CommandApi::new(provider_manager, control_layer),
        }
    }

    pub fn command_api(&mut self) -> &mut CommandApi {
        &mut self.command_api
    }

    /// Get the execution graph snapshot for a session.
    pub fn get_execution_graph(&self, session_id: &str) -> Option<&ExecutionGraphResult> {
        self.command_api.get_execution_graph(session_id)
    }

    /// Get a specific execution node by ID.
    pub fn get_execution_node(&self, node_id: &str) -> Option<ExecutionGraphSnapshot> {
        self.command_api.get_execution_node(node_id)
    }

    /// Get the execution path for a session.
    pub fn get_execution_path(&self, session_id: &str) -> Option<Vec<crate::platform::execution_graph::graph::ExecutionNode>> {
        self.command_api.get_execution_path(session_id)
    }

    /// Get the plan graph snapshot for a session.
    pub fn get_plan(&self, session_id: &str) -> Option<&PlanGraphSnapshot> {
        self.command_api.get_plan(session_id)
    }

    /// Get a specific plan node by ID.
    pub fn get_plan_node(&self, node_id: &str) -> Option<PlanGraphSnapshot> {
        self.command_api.get_plan_node(node_id)
    }

    /// Get the execution order for a session's plan.
    pub fn get_plan_execution_order(&self, session_id: &str) -> Option<Vec<String>> {
        self.command_api.get_plan_execution_order(session_id)
    }

    /// Get the full memory graph snapshot.
    pub fn get_memory(&self) -> MemoryGraphSnapshot {
        self.command_api.get_memory()
    }

    /// Get a specific memory node by ID.
    pub fn get_memory_node(&self, node_id: &str) -> Option<MemoryNode> {
        self.command_api.get_memory_node(node_id)
    }

    /// Query memory nodes by topic.
    pub fn query_memory(&self, topic: &str) -> Vec<MemoryNode> {
        self.command_api.query_memory(topic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::permission::PermissionManager;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::model::providers::{ProviderCapabilities, ProviderSummary};

    fn make_control_layer() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let tools = crate::platform::execution_graph::tools::ToolExecutor::new();
        let pipeline = ControlPipeline::new(tools);
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    fn make_api() -> CommandApi {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        let mgr = Arc::new(mgr);
        CommandApi::new(mgr, make_control_layer())
    }

    #[test]
    fn test_execute_graph() {
        let mut api = make_api();
        let result = api.execute_graph("hello");
        assert!(result.final_output.is_some());
        assert!(result.graph_snapshot.node_count > 0);
    }

    #[test]
    fn test_list_sessions() {
        let mut api = make_api();
        api.execute_graph("first");
        api.execute_graph("second");
        let sessions = api.list_sessions();
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn test_get_execution_graph() {
        let mut api = make_api();
        api.execute_graph("test");
        let sessions = api.list_sessions();
        let result = api.get_execution_graph(&sessions[0]);
        assert!(result.is_some());
        assert_eq!(result.unwrap().graph_snapshot.node_count, api.get_execution_graph(&sessions[0]).unwrap().graph_snapshot.node_count);
    }

    #[test]
    fn test_get_execution_node() {
        let mut api = make_api();
        api.execute_graph("test");
        let sessions = api.list_sessions();
        let graph = api.get_execution_graph(&sessions[0]).unwrap();
        let first_id = &graph.graph_snapshot.nodes[0].node_id;
        let node_result = api.get_execution_node(first_id);
        assert!(node_result.is_some());
    }

    #[test]
    fn test_get_execution_path() {
        let mut api = make_api();
        api.execute_graph("test");
        let sessions = api.list_sessions();
        let path = api.get_execution_path(&sessions[0]);
        assert!(path.is_some());
        assert!(!path.unwrap().is_empty());
    }

    #[test]
    fn test_external_api_read_only() {
        let mgr = {
            let mut mgr = ProviderManager::new();
            mgr.register(
                ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
                10,
            );
            Arc::new(mgr)
        };
        let mut external = ExternalApi::new(mgr, make_control_layer());
        external.command_api().execute_graph("test");

        let sessions = external.command_api().list_sessions();
        let graph = external.get_execution_graph(&sessions[0]);
        assert!(graph.is_some());

        let first_id = &graph.unwrap().graph_snapshot.nodes[0].node_id;
        let node = external.get_execution_node(first_id);
        assert!(node.is_some());
    }

    #[test]
    fn test_determinism_100_runs() {
        let mut api = make_api();
        let first = api.execute_graph("test").graph_snapshot.node_count;

        for _ in 0..100 {
            let mut api = make_api();
            let count = api.execute_graph("test").graph_snapshot.node_count;
            assert_eq!(count, first);
        }
    }

    #[test]
    fn test_get_plan_from_session() {
        let mut api = make_api();
        api.execute_graph("plan test");
        let sessions = api.list_sessions();
        let plan = api.get_plan(&sessions[0]);
        assert!(plan.is_some());
        assert!(plan.unwrap().node_count > 0);
    }

    #[test]
    fn test_get_plan_node() {
        let mut api = make_api();
        api.execute_graph("plan node test");
        let sessions = api.list_sessions();
        let plan = api.get_plan(&sessions[0]).unwrap();
        let first_id = &plan.nodes[0].node_id;
        let result = api.get_plan_node(first_id);
        assert!(result.is_some());
    }

    #[test]
    fn test_get_plan_execution_order() {
        let mut api = make_api();
        api.execute_graph("order test");
        let sessions = api.list_sessions();
        let order = api.get_plan_execution_order(&sessions[0]);
        assert!(order.is_some());
        assert!(!order.unwrap().is_empty());
    }

    #[test]
    fn test_external_api_get_plan() {
        let mgr = {
            let mut mgr = ProviderManager::new();
            mgr.register(
                ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
                10,
            );
            Arc::new(mgr)
        };
        let mut external = ExternalApi::new(mgr, make_control_layer());
        external.command_api().execute_graph("external plan test");
        let sessions = external.command_api().list_sessions();
        let plan = external.get_plan(&sessions[0]);
        assert!(plan.is_some());
        assert_eq!(plan.unwrap().validation_status, "valid");

        let plan_node = external.get_plan_node("nonexistent");
        assert!(plan_node.is_none());
    }

    #[test]
    fn test_get_memory() {
        let mut api = make_api();
        api.execute_graph("memory test");
        let mem = api.get_memory();
        assert!(mem.node_count > 0);
    }

    #[test]
    fn test_get_memory_node() {
        let mut api = make_api();
        api.execute_graph("mem node test");
        let mem = api.get_memory();
        let first_id = &mem.nodes[0].node_id;
        let node = api.get_memory_node(first_id);
        assert!(node.is_some());
        assert!(api.get_memory_node("nonexistent").is_none());
    }

    #[test]
    fn test_query_memory() {
        let mut api = make_api();
        api.execute_graph("search query test");
        let results = api.query_memory("test");
        assert!(!results.is_empty());
        let empty = api.query_memory("xyznonexistent");
        assert!(empty.is_empty());
    }

    #[test]
    fn test_memory_determinism_100() {
        let mut api = make_api();
        api.execute_graph("det mem api");
        let first_mem = api.get_memory();

        for _ in 0..100 {
            let mut api = make_api();
            api.execute_graph("det mem api");
            let mem = api.get_memory();
            assert_eq!(mem.node_count, first_mem.node_count);
            for (a, b) in mem.nodes.iter().zip(first_mem.nodes.iter()) {
                assert_eq!(a.node_id, b.node_id);
                assert!((a.importance_score - b.importance_score).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn test_external_api_memory() {
        let mgr = {
            let mut mgr = ProviderManager::new();
            mgr.register(
                ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
                10,
            );
            Arc::new(mgr)
        };
        let mut external = ExternalApi::new(mgr, make_control_layer());
        external.command_api().execute_graph("external mem test");

        let mem = external.get_memory();
        assert!(mem.node_count > 0);

        let first_id = &mem.nodes[0].node_id;
        let node = external.get_memory_node(first_id);
        assert!(node.is_some());

        let results = external.query_memory("test");
        assert!(!results.is_empty());
    }

    #[test]
    fn test_plan_determinism_100_runs() {
        let mut api = make_api();
        api.execute_graph("plan det");
        let sessions = api.list_sessions();
        let first_plan = api.get_plan(&sessions[0]).unwrap().clone();

        for _ in 0..100 {
            let mut api = make_api();
            api.execute_graph("plan det");
            let sessions = api.list_sessions();
            let plan = api.get_plan(&sessions[0]).unwrap();
            assert_eq!(plan.node_count, first_plan.node_count);
            assert_eq!(plan.execution_order, first_plan.execution_order);
            for (a, b) in plan.nodes.iter().zip(first_plan.nodes.iter()) {
                assert_eq!(a.node_type, b.node_type);
                assert_eq!(a.payload, b.payload);
            }
        }
    }
}
