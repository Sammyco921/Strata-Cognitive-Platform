use crate::platform::agent::AgentLoopController;
use crate::platform::capability::build_standard_capability_graph;
use crate::platform::control::permission::PermissionManager;
use crate::platform::control::pipeline::ControlPipeline;
use crate::platform::control::ControlLayer;
use crate::platform::execution_graph::api::ExternalApi;

/// Single composition root for the entire Strata platform.
///
/// Constructed ONLY in MacLauncher. Passed by reference to all consumers.
/// Never rebuilt after creation. Owns all runtime system objects.
///
/// Ownership:
/// - ExternalApi transitively owns ControlLayer + ExecutionGraphRuntime + CommandApi
/// - AgentLoopController owns ModelEngine + session state
/// - ProviderManager is consumed by ExternalApi at construction
pub struct CompositionRoot {
    pub external_api: ExternalApi,
    pub agent_controller: AgentLoopController,
}

impl CompositionRoot {
    /// Build the full system composition root.
    ///
    /// This is the ONLY place in the entire codebase where runtime
    /// objects are constructed. All other modules receive pre-built
    /// references via dependency injection.
    pub fn build() -> Self {
        let mgr = crate::platform::launcher::build_provider_manager();

        // Build single ControlLayer (owns the only ToolExecutor via ControlPipeline)
        let capability_graph = build_standard_capability_graph();
        let pipeline_tools = crate::platform::execution_graph::tools::build_d1_executor();

        // R2 startup assertion: every CapabilityNode must have a registered tool handler
        #[cfg(debug_assertions)]
        {
            let missing: Vec<&str> = capability_graph
                .all_nodes()
                .iter()
                .filter(|node| pipeline_tools.get_tool(&node.tool_contract.tool_name).is_none())
                .map(|node| node.tool_contract.tool_name.as_str())
                .collect();
            if !missing.is_empty() {
                panic!(
                    "R2 assertion failed: {} CapabilityNode(s) have no registered tool handler: {:?}",
                    missing.len(),
                    missing
                );
            }
        }

        let pipeline = ControlPipeline::new(pipeline_tools);
        let permission_manager = PermissionManager::new();
        let control_layer = ControlLayer::new(capability_graph, pipeline, permission_manager);

        // ExternalApi receives ControlLayer — all tool execution routes through it
        let api = ExternalApi::new(std::sync::Arc::new(mgr), control_layer);

        CompositionRoot {
            external_api: api,
            agent_controller: AgentLoopController::new(),
        }
    }
}
