// Strata Platform — ModelOutlet
//
// The single gateway for all model execution in the Strata Platform.
// ALL model execution MUST route through ModelOutlet. No provider,
// UI, or service layer may call a model provider directly.
//
// ## Flow
// ```text
// ModelRequest
//      │
//      ▼
// ModelOutlet::execute(request)
//      │
//      ├── 1. ModelRouter::route(request, selector) → provider_id
//      ├── 2. ProviderManager::execute(provider_id, request) → output
//      ├── 3. normalize::to_canonical(output, ...) → CanonicalModelResponse
//      │
//      ▼
// CanonicalModelResponse (ONLY output type)
// ```

use crate::platform::model::providers::registry::ProviderManager;

use super::normalize::normalize_error;
use super::router::{ModelRouter, ProviderSelector};
use super::types::{CanonicalModelResponse, ModelOutletError, ModelRequest};

/// The single gateway for all model execution.
///
/// ## Contract
/// - ALL model execution routes through this struct
/// - No provider is ever called directly by consumers
/// - Routes deterministically based on ModelRouter rules
/// - All outputs are normalized to CanonicalModelResponse
/// - Errors are also normalized to CanonicalModelResponse (never panics)
///
/// ## Thread safety
/// ModelOutlet is `Send` + `Sync` when the contained providers are.
/// Internally it uses read-only references — no locks needed.
#[derive(Debug)]
pub struct ModelOutlet {
    manager: ProviderManager,
    router: ModelRouter,
}

impl ModelOutlet {
    /// Create a new ModelOutlet with the given provider manager and router.
    pub fn new(manager: ProviderManager, router: ModelRouter) -> Self {
        ModelOutlet { manager, router }
    }

    /// Execute a model request through the outlet pipeline.
    ///
    /// Returns CanonicalModelResponse on success or error.
    /// Errors are normalized to CanonicalModelResponse format and
    /// are never panics.
    pub fn execute(&self, request: &ModelRequest) -> CanonicalModelResponse {
        // Step 1: Route
        let provider_id = match self.router.route(request, &self.manager) {
            Some(id) => id,
            None => {
                return normalize_error(
                    "system",
                    &ModelOutletError::NoProviderFound("no route available".to_string()),
                );
            }
        };

        // Step 2: Execute through ProviderManager
        let result = self.manager.execute(&provider_id, request);

        // Step 3: Normalize
        match result {
            Ok(response) => response,
            Err(e) => normalize_error(&provider_id, &e),
        }
    }

    /// Reference access to the ProviderManager for introspection.
    pub fn manager(&self) -> &ProviderManager {
        &self.manager
    }

    /// Reference access to the router for introspection.
    pub fn router(&self) -> &ModelRouter {
        &self.router
    }
}

/// `ProviderSelector` implementation for `ProviderManager`.
impl ProviderSelector for ProviderManager {
    fn is_registered(&self, id: &str) -> bool {
        self.get_provider(id).is_some()
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.is_enabled(id)
    }

    fn get_priority(&self, id: &str) -> u32 {
        self.get_priority(id)
    }

    fn meets_capability(&self, id: &str, requirement: &super::types::CapabilityRequirement) -> bool {
        self.meets_capability(id, requirement)
    }

    fn list_enabled_sorted(&self) -> Vec<String> {
        self.list_enabled_sorted()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::outlet::registry::ModelProvider;
    use crate::platform::model::outlet::types::{CapabilityRequirement, ModelMetadata};
    use crate::platform::model::providers::health::ProviderHealth;
    use crate::platform::model::{
        ModelIntent, QueryType, ReferencedSnapshot, TargetScope,
    };
    use crate::platform::observability::types::SystemSnapshot;
    use std::collections::BTreeMap;

    /// A deterministic test provider.
    #[derive(Debug)]
    struct EchoProvider;

    impl ModelProvider for EchoProvider {
        fn provider_id(&self) -> &str { "echo" }
        fn execute(&self, request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError> {
            Ok(CanonicalModelResponse {
                response_text: format!("echo: {:?}", request.intent.query_type),
                confidence: request.intent.confidence,
                referenced_snapshots: request.snapshots.clone(),
                provider_id: "echo".to_string(),
                model_metadata: ModelMetadata {
                    provider_version: "1.0".to_string(),
                    latency_ms: None,
                },
                structured: None,
            })
        }
        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                provider_version: "1.0".to_string(),
                latency_ms: None,
            }
        }
    }

    #[derive(Debug)]
    struct FailingProvider;

    impl ModelProvider for FailingProvider {
        fn provider_id(&self) -> &str { "fail" }
        fn execute(&self, _request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError> {
            Err(ModelOutletError::ProviderExecutionFailed("intentional".to_string()))
        }
        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                provider_version: "0.0".to_string(),
                latency_ms: None,
            }
        }
    }

    fn make_outlet() -> ModelOutlet {
        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            0,
        );
        mgr.register_with_metadata(
            Box::new(FailingProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            0,
        );
        let router = ModelRouter::new().with_default("echo");
        ModelOutlet::new(mgr, router)
    }

    fn make_request() -> ModelRequest {
        ModelRequest {
            intent: ModelIntent {
                query_type: QueryType::QuerySystem,
                entities: BTreeMap::new(),
                target_scope: TargetScope::System,
                confidence: 0.8,
            },
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        }
    }

    #[test]
    fn test_outlet_basic_execution() {
        let outlet = make_outlet();
        let req = make_request();
        let response = outlet.execute(&req);
        assert!(response.response_text.contains("echo:"));
        assert_eq!(response.provider_id, "echo");
        assert!(!response.response_text.is_empty());
    }

    #[test]
    fn test_outlet_error_handling() {
        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(FailingProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            0,
        );
        let router = ModelRouter::new().with_default("fail");
        let outlet = ModelOutlet::new(mgr, router);
        let req = make_request();
        let response = outlet.execute(&req);
        assert_eq!(response.confidence, 0.0);
        assert!(!response.response_text.is_empty());
    }

    #[test]
    fn test_outlet_no_route() {
        let mgr = ProviderManager::new();
        let router = ModelRouter::new();
        let outlet = ModelOutlet::new(mgr, router);
        let req = make_request();
        let response = outlet.execute(&req);
        assert_eq!(response.confidence, 0.0);
        assert!(response.response_text.contains("no route"));
    }

    #[test]
    fn test_outlet_preserves_snapshots() {
        let outlet = make_outlet();
        let snap = SystemSnapshot {
            schema_version: 1,
            generated_at_sequence: 0,
            active_session: None,
            session_count: 0,
            trace_count: 0,
            memory_summary: crate::platform::observability::types::MemorySummary {
                update_counter: 0,
                last_updated_trace_id: String::new(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: crate::platform::observability::types::GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            last_execution: None,
        };
        let mut req = make_request();
        req.snapshots = vec![ReferencedSnapshot::System(snap)];
        let response = outlet.execute(&req);
        assert_eq!(response.referenced_snapshots.len(), 1);
    }

    #[test]
    fn test_outlet_introspection() {
        let outlet = make_outlet();
        assert_eq!(outlet.manager().len(), 2);
        assert!(outlet.router().can_route(&make_request(), outlet.manager()));
    }

    #[test]
    fn test_outlet_deterministic_100_runs() {
        let outlet = make_outlet();
        let req = make_request();
        let reference = outlet.execute(&req);
        for i in 0..100 {
            let response = outlet.execute(&req);
            assert_eq!(response.response_text, reference.response_text,
                "run {}: non-deterministic output", i);
            assert_eq!(response.provider_id, reference.provider_id);
            assert_eq!(response.confidence, reference.confidence);
        }
    }

    // ── Runtime validation: ConfigStore → ProviderManager → Router → Outlet ──
    //
    // These tests verify the full chain using test providers (EchoProvider)
    // registered through ProviderManager alongside config-driven providers.
    // Real HTTP-based providers (Ollama, OpenAI, Claude) are tested for
    // their config/metadata integration only, not for actual execution.

    fn make_echo_mgr() -> ProviderManager {
        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            1,
        );
        mgr
    }

    #[test]
    fn test_config_to_outlet_chain() {
        use crate::platform::model::providers::config::{ProviderConfig, ProviderConfigStore};

        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2").with_priority(10));
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        // Verify config loaded correctly
        assert_eq!(mgr.len(), 1);
        assert!(mgr.is_enabled("ollama"));
        assert_eq!(mgr.get_priority("ollama"), 10);
        assert!(mgr.get_capabilities("ollama").is_some());

        // Now create outlet with echo provider for execution test
        let mut exec_mgr = make_echo_mgr();
        exec_mgr.register_with_metadata(
            Box::new(crate::platform::model::providers::OllamaProvider::new(
                ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2"),
            )),
            crate::platform::model::providers::ProviderCapabilities::ollama(),
            ProviderHealth::unknown(true),
            10,
        );
        let router = ModelRouter::new().with_default("echo");
        let outlet = ModelOutlet::new(exec_mgr, router);
        let req = make_request();
        let response = outlet.execute(&req);
        assert_eq!(response.provider_id, "echo");
        assert!(response.response_text.contains("echo:"));
    }

    #[test]
    fn test_config_to_outlet_priority_routing() {
        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            10,
        );
        mgr.register_with_metadata(
            Box::new(crate::platform::model::providers::OllamaProvider::new(
                crate::platform::model::providers::ProviderConfig::new(
                    "ollama", "http://localhost:11434", "llama3.2",
                ),
            )),
            crate::platform::model::providers::ProviderCapabilities::ollama(),
            ProviderHealth::unknown(true),
            1,
        );

        let router = ModelRouter::new();
        let req = make_request();
        let outlet = ModelOutlet::new(mgr, router);
        let response = outlet.execute(&req);
        // ollama has priority 1, echo has priority 10 → ollama should be selected
        assert_eq!(response.provider_id, "ollama");
    }

    #[test]
    fn test_config_to_outlet_disabled_provider_skipped() {
        use crate::platform::model::providers::config::ProviderConfig;
        use crate::platform::model::providers::ProviderCapabilities;

        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            10,
        );
        mgr.register_with_metadata(
            Box::new(crate::platform::model::providers::OllamaProvider::new(
                ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2").disabled(),
            )),
            ProviderCapabilities::ollama(),
            ProviderHealth::unknown(false),
            1,
        );

        let router = ModelRouter::new().with_default("ollama");
        let outlet = ModelOutlet::new(mgr, router);
        let req = make_request();
        let response = outlet.execute(&req);
        // ollama is disabled with priority 1, echo is enabled with priority 10
        // default is ollama but it's disabled → should fall through to echo
        assert_eq!(response.provider_id, "echo");
    }

    #[test]
    fn test_config_to_outlet_unknown_vendor_skipped() {
        use crate::platform::model::providers::config::{ProviderConfig, ProviderConfigStore};

        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("unknown_vendor", "http://example.com", "model"));
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        assert!(mgr.is_empty());

        let router = ModelRouter::new();
        let outlet = ModelOutlet::new(mgr, router);
        let req = make_request();
        let response = outlet.execute(&req);
        assert_eq!(response.confidence, 0.0);
        assert!(response.response_text.contains("no route"));
    }

    #[test]
    fn test_config_initialized_manager_state() {
        use crate::platform::model::providers::config::{ProviderConfig, ProviderConfigStore};

        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2").with_priority(5));
        store.add(ProviderConfig::new("openai", "https://api.openai.com/v1", "gpt-4").with_priority(1));
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);

        // Verify manager state
        assert_eq!(mgr.len(), 2);
        assert_eq!(mgr.get_priority("ollama"), 5);
        assert_eq!(mgr.get_priority("openai"), 1);
        assert!(mgr.is_enabled("ollama"));
        assert!(mgr.is_enabled("openai"));
        assert!(mgr.get_capabilities("ollama").is_some());
        assert!(mgr.get_capabilities("openai").is_some());

        // Verify priority ordering
        let sorted = mgr.list_enabled_sorted();
        assert_eq!(sorted, vec!["openai", "ollama"]);

        // Verify capability matching
        let req = CapabilityRequirement {
            requires_tool_calling: true,
            requires_structured_output: false,
            requires_vision: false,
            min_context_window: 0,
        };
        assert!(mgr.meets_capability("ollama", &req));
        assert!(mgr.meets_capability("openai", &req));
    }

    #[test]
    fn test_config_to_outlet_capability_routing() {
        use crate::platform::model::outlet::types::ExecutionContext;

        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            1,
        );
        mgr.register_with_metadata(
            Box::new(crate::platform::model::providers::OllamaProvider::new(
                crate::platform::model::providers::ProviderConfig::new(
                    "ollama", "http://localhost:11434", "llama3.2",
                ),
            )),
            crate::platform::model::providers::ProviderCapabilities::ollama(),
            ProviderHealth::unknown(true),
            10,
        );

        let router = ModelRouter::new();
        let mut req = make_request();
        req.execution_context = Some(ExecutionContext {
            retry_count: 0,
            max_tokens: None,
            temperature: None,
            capability_requirement: Some(CapabilityRequirement {
                requires_tool_calling: true,
                requires_structured_output: false,
                requires_vision: false,
                min_context_window: 0,
            }),
        });
        let outlet = ModelOutlet::new(mgr, router);
        let response = outlet.execute(&req);
        // Echo has basic (no tool_calling), ollama has tool_calling=true
        // Even though echo has priority 1 and ollama has priority 10,
        // only ollama matches the capability requirement
        assert_eq!(response.provider_id, "ollama");
    }

    #[test]
    fn test_config_to_outlet_100_run_determinism() {
        let mut mgr = ProviderManager::new();
        mgr.register_with_metadata(
            Box::new(EchoProvider),
            crate::platform::model::providers::ProviderCapabilities::basic(),
            ProviderHealth::unknown(true),
            10,
        );
        mgr.register_with_metadata(
            Box::new(crate::platform::model::providers::OllamaProvider::new(
                crate::platform::model::providers::ProviderConfig::new(
                    "ollama", "http://localhost:11434", "llama3.2",
                ),
            )),
            crate::platform::model::providers::ProviderCapabilities::ollama(),
            ProviderHealth::unknown(true),
            1,
        );

        let router = ModelRouter::new().with_default("echo");
        let outlet = ModelOutlet::new(mgr, router);
        let req = make_request();
        let reference = outlet.execute(&req);
        for _ in 0..100 {
            let response = outlet.execute(&req);
            assert_eq!(response.provider_id, reference.provider_id);
            assert_eq!(response.response_text, reference.response_text);
            assert_eq!(response.confidence, reference.confidence);
        }
    }
}
