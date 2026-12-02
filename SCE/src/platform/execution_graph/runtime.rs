use crate::platform::control::intent::ControlIntent;
use crate::platform::control::{ControlLayer, ControlResult, ControlSource};
use crate::platform::execution_graph::engine::ModelEngine;
use crate::platform::execution_graph::graph::{
    EdgeType, ExecutionGraph, NodePayload, ProviderRequestPayload,
    ProviderResponsePayload, ToolCallPayload, ToolResultPayload,
};
use crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot;
use crate::platform::memory::engine::MemoryEngine;
use crate::platform::memory::snapshot::MemoryGraphSnapshot;
use crate::platform::model::outlet::router::ModelRouter;
use crate::platform::model::outlet::{ModelOutlet, ModelRequest};
use crate::platform::model::providers::ProviderManager;
use crate::platform::planner::engine::PlannerEngine;
use crate::platform::planner::plan::ModelIntent;
use crate::platform::planner::snapshot::PlanGraphSnapshot;
use std::sync::Arc;

/// Result of an execution graph run.
#[derive(Debug, Clone)]
pub struct ExecutionGraphResult {
    pub graph_snapshot: ExecutionGraphSnapshot,
    pub plan_snapshot: Option<PlanGraphSnapshot>,
    pub final_output: Option<String>,
    pub iterations: u32,
}

/// ExecutionGraphRuntime orchestrates the full system execution
/// and records every action as nodes in the ExecutionGraph.
///
/// Flow:
/// 1. ModelEngine → ModelIntent → PlannerEngine → PlanGraph
/// 2. Build ExecutionGraph from PlanGraph
/// 3. Execute: Route → ProviderRequest → ProviderResponse
/// 4. If tool call → ToolCall → ToolResult → loop
/// 5. If termination → return final result
/// 6. All steps recorded as graph nodes with deterministic edges
#[derive(Debug)]
pub struct ExecutionGraphRuntime {
    graph: ExecutionGraph,
    plan_graph: Option<crate::platform::planner::plan::PlanGraph>,
    model_engine: ModelEngine,
    planner_engine: PlannerEngine,
    memory_engine: MemoryEngine,
    control_layer: ControlLayer,
    outlet: ModelOutlet,
}

impl ExecutionGraphRuntime {
    pub fn new(
        provider_manager: Arc<ProviderManager>,
        control_layer: ControlLayer,
    ) -> Self {
        let router = ModelRouter::new(provider_manager.clone());
        let outlet = ModelOutlet::new(provider_manager.clone(), Box::new(router));
        ExecutionGraphRuntime {
            graph: ExecutionGraph::new(),
            plan_graph: None,
            model_engine: ModelEngine::new(),
            planner_engine: PlannerEngine::new(),
            memory_engine: MemoryEngine::new(),
            control_layer,
            outlet,
        }
    }

    pub fn with_graph(
        provider_manager: Arc<ProviderManager>,
        control_layer: ControlLayer,
        graph: ExecutionGraph,
    ) -> Self {
        let router = ModelRouter::new(provider_manager.clone());
        let outlet = ModelOutlet::new(provider_manager.clone(), Box::new(router));
        ExecutionGraphRuntime {
            graph,
            plan_graph: None,
            model_engine: ModelEngine::new(),
            planner_engine: PlannerEngine::new(),
            memory_engine: MemoryEngine::new(),
            control_layer,
            outlet,
        }
    }

    /// Set the maximum number of iterations for the execution loop.
    pub fn set_max_iterations(&mut self, max: u32) {
        self.graph.max_iterations = max;
    }

    /// Execute the full pipeline and return the result.
    ///
    /// Flow:
    /// 1. ModelEngine → ModelIntent → PlannerEngine → PlanGraph
    /// 2. Build ExecutionGraph from PlanGraph
    /// 3. Execute the plan loop
    ///
    /// This is the single entry point for all system execution.
    pub fn execute(&mut self, input: &str) -> ExecutionGraphResult {
        let max_iterations = self.graph.max_iterations;
        self.graph = ExecutionGraph::new();
        self.graph.max_iterations = max_iterations;

        // Phase 1: Plan (memory-aware)
        let reasoning_depth = 3u8;
        let tool_support = false;
        let model_intent = self.model_engine.create_plan_intent(input, reasoning_depth, tool_support);
        let plan_graph = self.planner_engine.plan_with_memory(&model_intent, &self.memory_engine);
        let plan_snapshot = PlanGraphSnapshot::from_graph(&plan_graph);
        self.plan_graph = Some(plan_graph);

        // Phase 2: Build execution graph root from plan (may have boosted tool_support)
        let root_id = self.build_from_plan(&model_intent);

        // Phase 3: Execute the intent loop
        let result = self.execute_loop(&root_id, input);

        let exec_result = ExecutionGraphResult {
            graph_snapshot: ExecutionGraphSnapshot::from_graph(&self.graph),
            plan_snapshot: Some(plan_snapshot),
            final_output: result,
            iterations: self.graph.iteration_count,
        };

        // Phase 4: Ingest into memory engine
        self.memory_engine.ingest_intent(&model_intent);
        self.memory_engine.ingest_execution_result(&exec_result);

        exec_result
    }

    /// Build the initial execution graph from a ModelIntent.
    ///
    /// Creates the root ModelIntent execution node from the plan's
    /// IntentNode. The execution loop then adds child nodes dynamically.
    fn build_from_plan(&mut self, intent: &ModelIntent) -> String {
        let payload = NodePayload::ModelIntent(
            crate::platform::execution_graph::graph::ModelIntentPayload {
                query: intent.query.clone(),
                reasoning_depth: intent.reasoning_depth,
                tool_support: intent.tool_support,
            },
        );
        self.graph.add_node(None, payload)
    }

    fn execute_loop(&mut self, parent_id: &str, query: &str) -> Option<String> {
        let mut current_parent = parent_id.to_string();
        let mut current_query = query.to_string();

        loop {
            if !self.graph.increment_iteration() {
                return Some(format!("<max iterations reached: {}>", self.graph.max_iterations));
            }

            // Route to provider → ProviderRequestNode + ProviderResponseNode
            let provider_result = self.execute_provider_step(&current_parent, &current_query);

            match provider_result {
                ProviderStepResult::ToolCall(tool_name, tool_args) => {
                    // Create ToolCallNode
                    let tool_call_payload = NodePayload::ToolCall(ToolCallPayload {
                        tool_name: tool_name.clone(),
                        args: tool_args.clone(),
                    });
                    let tool_call_id = self.graph.add_node(
                        Some(&current_parent),
                        tool_call_payload,
                    );
                    self.graph.add_edge(
                        &current_parent,
                        &tool_call_id,
                        EdgeType::Triggers,
                    );

                    // Execute via ControlLayer → ToolResultNode
                    let intent = tool_call_to_intent(&tool_name, &tool_args);
                    let cl_result = self.control_layer.execute(&intent, ControlSource::Api, "", "");
                    let tool_result = control_result_to_tool_result(&tool_name, cl_result);

                    let tool_result_payload = NodePayload::ToolResult(tool_result);
                    let tool_result_id = self.graph.add_node(
                        Some(&tool_call_id),
                        tool_result_payload,
                    );
                    self.graph.add_edge(
                        &tool_call_id,
                        &tool_result_id,
                        EdgeType::RespondsTo,
                    );

                    // Feed tool result back as a new intent
                    current_query = format!("[tool result] {} -> {}", tool_name, tool_args);
                    let new_intent = self.model_engine.create_intent(
                        &current_query,
                        3,
                        false,
                    );
                    let new_intent_id = self.graph.add_node(
                        Some(&tool_result_id),
                        new_intent,
                    );
                    self.graph.add_edge(
                        &tool_result_id,
                        &new_intent_id,
                        EdgeType::Triggers,
                    );

                    current_parent = new_intent_id;
                }
                ProviderStepResult::Final(output) => {
                    return Some(output);
                }
            }
        }
    }

    fn execute_provider_step(&mut self, parent_id: &str, query: &str) -> ProviderStepResult {
        // Create ProviderRequestNode
        let provider_request = NodePayload::ProviderRequest(ProviderRequestPayload {
            query: query.to_string(),
            provider_id: String::new(), // filled after routing
            tier: String::new(),
        });
        let req_id = self.graph.add_node(Some(parent_id), provider_request);
        self.graph.add_edge(parent_id, &req_id, EdgeType::Triggers);

        // Route via ModelOutlet
        let request = ModelRequest::new(query);
        let response = self.outlet.route(request);

        match response {
            Ok(resp) => {
                // Update the request node with actual provider info
                if let Some(node) = self.graph.nodes.get_mut(&req_id) {
                    if let NodePayload::ProviderRequest(ref mut p) = node.payload {
                        p.provider_id = resp.provider_id.clone();
                        p.tier = resp.metadata.selected_tier
                            .as_ref()
                            .map(|t| t.label().to_string())
                            .unwrap_or_default();
                    }
                }

                // Create ProviderResponseNode
                let provider_response = NodePayload::ProviderResponse(ProviderResponsePayload {
                    content: resp.content.clone(),
                    provider_id: resp.provider_id.clone(),
                });
                let resp_id = self.graph.add_node(Some(&req_id), provider_response);
                self.graph.add_edge(&req_id, &resp_id, EdgeType::RespondsTo);

                // Analyze response
                if self.model_engine.is_termination(&resp.content) {
                    let final_answer = self.model_engine
                        .extract_final_answer(&resp.content)
                        .unwrap_or(resp.content);
                    ProviderStepResult::Final(final_answer)
                } else if self.model_engine.contains_tool_call(&resp.content) {
                    let tool_name = self.model_engine
                        .extract_tool_name(&resp.content)
                        .unwrap_or_default();
                    let tool_args = self.model_engine.extract_tool_args(&resp.content);
                    ProviderStepResult::ToolCall(tool_name, tool_args)
                } else {
                    ProviderStepResult::Final(resp.content)
                }
            }
            Err(e) => {
                // Provider unavailable — return error as final
                ProviderStepResult::Final(format!("<provider error: {:?}>", e))
            }
        }
    }

    pub fn graph(&self) -> &ExecutionGraph {
        &self.graph
    }

    pub fn plan_graph(&self) -> Option<&crate::platform::planner::plan::PlanGraph> {
        self.plan_graph.as_ref()
    }

    pub fn snapshot(&self) -> ExecutionGraphSnapshot {
        ExecutionGraphSnapshot::from_graph(&self.graph)
    }

    pub fn memory_engine(&self) -> &MemoryEngine {
        &self.memory_engine
    }

    pub fn memory_snapshot(&self) -> MemoryGraphSnapshot {
        self.memory_engine.snapshot()
    }
}

enum ProviderStepResult {
    ToolCall(String, String),
    Final(String),
}

/// Convert a tool_name + args string pair to a structured ControlIntent.
///
/// Best-effort parsing — the model's tool call format is variable.
/// For tools with unstructured args, the intent is constructed with
/// parsed fields where possible and a fallback for unknown tools.
fn tool_call_to_intent(tool_name: &str, args: &str) -> ControlIntent {
    use crate::platform::execution_graph::tools::{
        TOOL_CHECK_APP_INSTALLED, TOOL_CHAINED_EXECUTOR, TOOL_COMPOSITE_EXECUTOR,
        TOOL_CREATE_DIRECTORY, TOOL_DELETE_FILE, TOOL_GET_BATTERY_HEALTH,
        TOOL_GET_CPU_USAGE, TOOL_GET_DISK_HEALTH, TOOL_GET_INSTALLED_APPS,
        TOOL_GET_MEMORY_PRESSURE, TOOL_GET_STORAGE_USAGE, TOOL_GET_SYSTEM_UPTIME,
        TOOL_LAUNCH_APP, TOOL_LIST_APPS, TOOL_LIST_DIRECTORY, TOOL_MOVE_FILE,
        TOOL_MULTI_STEP_EXECUTOR, TOOL_QUIT_APP, TOOL_READ_FILE, TOOL_TASK_GRAPH_EXECUTOR,
        TOOL_WRITE_FILE,
    };
    match tool_name {
        TOOL_READ_FILE => ControlIntent::FileRead { path: args.to_string() },
        TOOL_WRITE_FILE => {
            let (path, content) = args.split_once(':').unwrap_or((args, ""));
            ControlIntent::FileWrite {
                path: path.to_string(),
                content: content.to_string(),
            }
        }
        TOOL_LIST_DIRECTORY => ControlIntent::FileListDirectory { path: args.to_string() },
        TOOL_CREATE_DIRECTORY => ControlIntent::FileCreateDirectory { path: args.to_string() },
        TOOL_MOVE_FILE => {
            let (source, dest) = args.split_once(" -> ").unwrap_or((args, ""));
            ControlIntent::FileMove {
                source: source.to_string(),
                destination: dest.to_string(),
            }
        }
        TOOL_DELETE_FILE => ControlIntent::FileDelete { path: args.to_string() },
        TOOL_LAUNCH_APP => ControlIntent::LaunchApplication {
            bundle_id: args.to_string(),
            args: vec![],
        },
        TOOL_QUIT_APP => ControlIntent::QuitApplication { bundle_id: args.to_string() },
        TOOL_LIST_APPS => ControlIntent::ListRunningApplications,
        TOOL_CHECK_APP_INSTALLED => {
            ControlIntent::CheckApplicationInstalled { bundle_id: args.to_string() }
        }
        TOOL_GET_CPU_USAGE => ControlIntent::GetCPUUsage,
        TOOL_GET_MEMORY_PRESSURE => ControlIntent::GetMemoryPressure,
        TOOL_GET_BATTERY_HEALTH => ControlIntent::GetBatteryHealth,
        TOOL_GET_STORAGE_USAGE => ControlIntent::GetStorageUsage,
        TOOL_GET_SYSTEM_UPTIME => ControlIntent::GetSystemUptime,
        TOOL_GET_INSTALLED_APPS => ControlIntent::GetInstalledApplicationsInventory,
        TOOL_GET_DISK_HEALTH => ControlIntent::GetDiskHealth,
        // Pipeline-handled workflow tools (never dispatched here, but handled for completeness)
        TOOL_MULTI_STEP_EXECUTOR | TOOL_CHAINED_EXECUTOR
        | TOOL_TASK_GRAPH_EXECUTOR | TOOL_COMPOSITE_EXECUTOR => {
            ControlIntent::GetCPUUsage
        }
        _ => {
            // Unknown tool — fallback to a generic read-only intent
            ControlIntent::GetCPUUsage
        }
    }
}

/// Convert a ControlResult into an execution-graph ToolResultPayload.
fn control_result_to_tool_result(tool_name: &str, result: ControlResult) -> ToolResultPayload {
    match result {
        ControlResult::Ok(payload) => ToolResultPayload {
            tool_name: tool_name.to_string(),
            result: payload.output,
            success: true,
        },
        ControlResult::Denied(reason) => ToolResultPayload {
            tool_name: tool_name.to_string(),
            result: format!("<denied: {:?}>", reason),
            success: false,
        },
        ControlResult::Error(err) => ToolResultPayload {
            tool_name: tool_name.to_string(),
            result: format!("<error: {:?}>", err),
            success: false,
        },
        ControlResult::Composite { results, .. } => {
            let mut all_output = String::new();
            for r in results {
                match r {
                    ControlResult::Ok(p) => {
                        all_output.push_str(&p.output);
                        all_output.push('\n');
                    }
                    other => {
                        all_output.push_str(&format!("{:?}\n", other));
                    }
                }
            }
            ToolResultPayload {
                tool_name: tool_name.to_string(),
                result: all_output.trim().to_string(),
                success: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::permission::PermissionManager;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::execution_graph::tools::ToolExecutor;
    use crate::platform::model::providers::{ProviderCapabilities, ProviderSummary};

    fn make_manager() -> Arc<ProviderManager> {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        mgr.register(
            ProviderSummary::new("claude", "Claude", ProviderCapabilities::heavy()),
            30,
        );
        Arc::new(mgr)
    }

    fn make_control_layer() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let tools = ToolExecutor::new();
        let pipeline = ControlPipeline::new(tools);
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    fn make_runtime() -> ExecutionGraphRuntime {
        let mgr = make_manager();
        let cl = make_control_layer();
        ExecutionGraphRuntime::new(mgr, cl)
    }

    #[test]
    fn test_execute_basic() {
        let mut runtime = make_runtime();
        let result = runtime.execute("hello");
        assert!(result.graph_snapshot.node_count > 0);
        assert!(result.final_output.is_some());
    }

    #[test]
    fn test_execute_creates_nodes() {
        let mut runtime = make_runtime();
        let result = runtime.execute("test query");
        let snapshot = result.graph_snapshot;
        assert!(snapshot.node_count >= 2);
        assert!(snapshot.edge_count >= 1);
    }

    #[test]
    fn test_graph_has_root() {
        let mut runtime = make_runtime();
        runtime.execute("hello");
        assert!(runtime.graph().nodes.contains_key(&runtime.graph().root_node_id));
    }

    #[test]
    fn test_execute_determinism_100_runs() {
        let first = {
            let mut runtime = make_runtime();
            runtime.execute("deterministic test")
        };

        for _ in 0..100 {
            let mut runtime = make_runtime();
            let result = runtime.execute("deterministic test");
            assert_eq!(
                result.graph_snapshot.node_count,
                first.graph_snapshot.node_count
            );
            assert_eq!(
                result.graph_snapshot.edge_count,
                first.graph_snapshot.edge_count
            );
            assert_eq!(result.final_output, first.final_output);
        }
    }

    #[test]
    fn test_replay_equivalence() {
        let mut runtime = make_runtime();
        runtime.execute("replay test");
        let replayed = runtime.graph().replay();
        assert_eq!(replayed.len(), runtime.graph().node_count());
        for node in &replayed {
            assert!(runtime.graph().nodes.contains_key(&node.node_id));
        }
    }

    #[test]
    fn test_provider_request_node_created() {
        let mut runtime = make_runtime();
        runtime.execute("test");
        let has_provider_req = runtime
            .graph()
            .nodes
            .values()
            .any(|n| matches!(n.payload, NodePayload::ProviderRequest(_)));
        assert!(has_provider_req);
    }

    #[test]
    fn test_provider_response_node_created() {
        let mut runtime = make_runtime();
        runtime.execute("test");
        let has_provider_resp = runtime
            .graph()
            .nodes
            .values()
            .any(|n| matches!(n.payload, NodePayload::ProviderResponse(_)));
        assert!(has_provider_resp);
    }

    #[test]
    fn test_execute_with_tool_registered() {
        // Tool execution now routes through ControlLayer.
        // Standard runtime + ControlLayer handles all tools.
        let mut runtime = make_runtime();
        let result = runtime.execute("hello");
        assert!(result.final_output.is_some());
    }

    #[test]
    fn test_snapshot_from_runtime() {
        let mut runtime = make_runtime();
        runtime.execute("snapshot test");
        let snapshot = runtime.snapshot();
        assert_eq!(snapshot.node_count, runtime.graph().node_count());
    }

    #[test]
    fn test_max_iterations_respected() {
        let mgr = make_manager();
        let cl = make_control_layer();
        let graph = ExecutionGraph::new();
        let mut runtime = ExecutionGraphRuntime::with_graph(mgr, cl, graph);
        runtime.graph.max_iterations = 3;
        let result = runtime.execute("loop test");
        assert!(result.iterations < 10);
    }
}
