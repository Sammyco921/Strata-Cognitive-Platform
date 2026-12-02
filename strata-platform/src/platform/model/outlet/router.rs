// Strata Platform — ModelRouter
//
// Deterministic routing of ModelRequests to the appropriate provider.
// All routing rules are centralized here. No provider selection logic
// exists outside this module.
//
// ## Routing Rules (deterministic, in priority order):
// 1. If `session_metadata.preferred_provider` is set, enabled, and registered → use it
// 2. If request has `capability_requirement` → highest-priority enabled provider meeting it
// 3. Enabled provider filtering (only enabled providers eligible for remaining rules)
// 4. Priority ordering (lower priority number = higher priority, tiebreak by provider_id)
// 5. Existing fallback behavior: low-confidence → fallback, query-type routing, default

use crate::platform::model::QueryType;

use super::types::{CapabilityRequirement, ModelRequest};

/// Interface for provider lookup used by the router.
///
/// Implemented by ProviderManager so the router can check
/// enablement, capabilities, and priority without depending
/// on the providers module directly.
pub trait ProviderSelector {
    /// Check if a provider ID is registered.
    fn is_registered(&self, id: &str) -> bool;

    /// Check if a provider is enabled.
    fn is_enabled(&self, id: &str) -> bool;

    /// Get the priority of a provider (lower = higher priority).
    fn get_priority(&self, id: &str) -> u32;

    /// Check if a provider meets a capability requirement.
    fn meets_capability(&self, id: &str, requirement: &CapabilityRequirement) -> bool;

    /// List all enabled provider IDs sorted by priority (ascending),
    /// with ties broken by provider_id (alphabetical).
    fn list_enabled_sorted(&self) -> Vec<String>;
}

/// Centralized, deterministic router for model execution requests.
///
/// ## Contract
/// - Pure routing — no business logic, no state mutation
/// - Deterministic: identical inputs → identical provider selection
/// - Only selects enabled, registered providers
#[derive(Debug)]
pub struct ModelRouter {
    default_provider_id: Option<String>,
    fallback_provider_id: Option<String>,
    query_type_routes: Vec<(QueryType, String)>,
}

impl ModelRouter {
    pub fn new() -> Self {
        ModelRouter {
            default_provider_id: None,
            fallback_provider_id: None,
            query_type_routes: Vec::new(),
        }
    }

    pub fn with_default(mut self, provider_id: &str) -> Self {
        self.default_provider_id = Some(provider_id.to_string());
        self
    }

    pub fn with_fallback(mut self, provider_id: &str) -> Self {
        self.fallback_provider_id = Some(provider_id.to_string());
        self
    }

    pub fn with_query_route(mut self, query_type: QueryType, provider_id: &str) -> Self {
        self.query_type_routes.push((query_type, provider_id.to_string()));
        self
    }

    /// Select the provider ID for the given request.
    ///
    /// Returns None if no suitable provider is available.
    pub fn route(&self, request: &ModelRequest, selector: &impl ProviderSelector) -> Option<String> {
        // Rule 1: Explicit provider request in session metadata
        if let Some(ref meta) = request.session_metadata {
            if let Some(ref preferred) = meta.preferred_provider {
                if selector.is_registered(preferred) && selector.is_enabled(preferred) {
                    return Some(preferred.clone());
                }
            }
        }

        // Rule 2: Capability match
        // If a capability requirement is explicitly specified but no
        // provider can meet it, return None — don't fall through.
        if let Some(ref exec_ctx) = request.execution_context {
            if let Some(ref cap_req) = exec_ctx.capability_requirement {
                let matched = selector
                    .list_enabled_sorted()
                    .into_iter()
                    .find(|id| selector.meets_capability(id, cap_req));
                return matched;
            }
        }

        // Rules 3+4: Enabled + priority ordering — fall through to existing rules
        // but all lookups now check is_enabled

        // Rule 5a: Low confidence → fallback
        if request.intent.confidence < 0.5 {
            if let Some(ref fallback) = self.fallback_provider_id {
                if selector.is_registered(fallback) && selector.is_enabled(fallback) {
                    return Some(fallback.clone());
                }
            }
        }

        // Rule 5b: Query-type-specific routing
        for (qt, provider_id) in &self.query_type_routes {
            if *qt == request.intent.query_type {
                if selector.is_registered(provider_id) && selector.is_enabled(provider_id) {
                    return Some(provider_id.clone());
                }
            }
        }

        // Rule 5c: Default
        if let Some(ref default) = self.default_provider_id {
            if selector.is_registered(default) && selector.is_enabled(default) {
                return Some(default.clone());
            }
        }

        // Final fallback: first enabled provider by priority
        selector.list_enabled_sorted().into_iter().next()
    }

    /// Check if the router has a valid route for the given request.
    pub fn can_route(&self, request: &ModelRequest, selector: &impl ProviderSelector) -> bool {
        self.route(request, selector).is_some()
    }
}

impl Default for ModelRouter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::{ModelIntent, TargetScope};
    use std::collections::BTreeMap;

    /// A test ProviderSelector implementation.
    struct TestSelector {
        providers: Vec<TestProviderEntry>,
    }

    struct TestProviderEntry {
        id: String,
        enabled: bool,
        priority: u32,
        tool_calling: bool,
        structured_output: bool,
        vision: bool,
        context_window: u64,
    }

    impl TestSelector {
        fn new() -> Self {
            TestSelector { providers: Vec::new() }
        }

        fn add(&mut self, id: &str, enabled: bool, priority: u32) {
            self.providers.push(TestProviderEntry {
                id: id.to_string(),
                enabled,
                priority,
                tool_calling: true,
                structured_output: true,
                vision: true,
                context_window: 128000,
            });
        }

        fn add_with_caps(
            &mut self,
            id: &str,
            enabled: bool,
            priority: u32,
            tool_calling: bool,
            structured_output: bool,
            vision: bool,
            context_window: u64,
        ) {
            self.providers.push(TestProviderEntry {
                id: id.to_string(),
                enabled,
                priority,
                tool_calling,
                structured_output,
                vision,
                context_window,
            });
        }
    }

    impl ProviderSelector for TestSelector {
        fn is_registered(&self, id: &str) -> bool {
            self.providers.iter().any(|p| p.id == id)
        }

        fn is_enabled(&self, id: &str) -> bool {
            self.providers.iter().find(|p| p.id == id).map(|p| p.enabled).unwrap_or(false)
        }

        fn get_priority(&self, id: &str) -> u32 {
            self.providers.iter().find(|p| p.id == id).map(|p| p.priority).unwrap_or(u32::MAX)
        }

        fn meets_capability(&self, id: &str, requirement: &CapabilityRequirement) -> bool {
            self.providers.iter().find(|p| p.id == id).map_or(false, |p| {
                (!requirement.requires_tool_calling || p.tool_calling)
                    && (!requirement.requires_structured_output || p.structured_output)
                    && (!requirement.requires_vision || p.vision)
                    && p.context_window >= requirement.min_context_window
            })
        }

        fn list_enabled_sorted(&self) -> Vec<String> {
            let mut enabled: Vec<&TestProviderEntry> =
                self.providers.iter().filter(|p| p.enabled).collect();
            enabled.sort_by(|a, b| a.priority.cmp(&b.priority).then(a.id.cmp(&b.id)));
            enabled.into_iter().map(|p| p.id.clone()).collect()
        }
    }

    fn make_request(query_type: QueryType, confidence: f64) -> ModelRequest {
        ModelRequest {
            intent: ModelIntent {
                query_type,
                entities: BTreeMap::new(),
                target_scope: TargetScope::Unspecified,
                confidence,
            },
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        }
    }

    fn make_enabled_selector() -> TestSelector {
        let mut sel = TestSelector::new();
        sel.add("default_provider", true, 10);
        sel.add("fallback_provider", true, 20);
        sel.add("graph_provider", true, 5);
        sel.add("session_provider", true, 15);
        sel
    }

    // ── Rule 1: Explicit provider ─────────────────────────────────────

    #[test]
    fn test_router_preferred_provider_from_metadata() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new().with_default("default_provider");
        let mut req = make_request(QueryType::QueryGraph, 0.9);
        req.session_metadata = Some(crate::platform::model::outlet::types::SessionMetadata {
            session_id: Some("s1".to_string()),
            preferred_provider: Some("graph_provider".to_string()),
            trace_count: 0,
            command_count: 0,
        });
        assert_eq!(router.route(&req, &sel), Some("graph_provider".to_string()));
    }

    #[test]
    fn test_router_preferred_provider_disabled_not_selected() {
        let mut sel = TestSelector::new();
        sel.add("preferred", false, 1);
        sel.add("enabled_provider", true, 10);
        let router = ModelRouter::new().with_default("enabled_provider");
        let mut req = make_request(QueryType::QuerySystem, 0.9);
        req.session_metadata = Some(crate::platform::model::outlet::types::SessionMetadata {
            session_id: Some("s1".to_string()),
            preferred_provider: Some("preferred".to_string()),
            trace_count: 0,
            command_count: 0,
        });
        assert_eq!(router.route(&req, &sel), Some("enabled_provider".to_string()));
    }

    // ── Rule 2: Capability match ──────────────────────────────────────

    #[test]
    fn test_router_capability_match() {
        let mut sel = TestSelector::new();
        sel.add_with_caps("basic", true, 10, false, false, false, 4096);
        sel.add_with_caps("advanced", true, 5, true, true, true, 128000);
        let router = ModelRouter::new().with_default("basic");
        let mut req = make_request(QueryType::QuerySystem, 0.9);
        req.execution_context = Some(crate::platform::model::outlet::types::ExecutionContext {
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
        assert_eq!(router.route(&req, &sel), Some("advanced".to_string()));
    }

    #[test]
    fn test_router_capability_match_vision() {
        let mut sel = TestSelector::new();
        sel.add_with_caps("no_vision", true, 10, true, true, false, 128000);
        sel.add_with_caps("has_vision", true, 20, true, true, true, 128000);
        let router = ModelRouter::new().with_default("no_vision");
        let mut req = make_request(QueryType::QuerySystem, 0.9);
        req.execution_context = Some(crate::platform::model::outlet::types::ExecutionContext {
            retry_count: 0,
            max_tokens: None,
            temperature: None,
            capability_requirement: Some(CapabilityRequirement {
                requires_tool_calling: false,
                requires_structured_output: false,
                requires_vision: true,
                min_context_window: 0,
            }),
        });
        assert_eq!(router.route(&req, &sel), Some("has_vision".to_string()));
    }

    #[test]
    fn test_router_capability_match_context_window() {
        let mut sel = TestSelector::new();
        sel.add_with_caps("small", true, 10, true, true, true, 4096);
        sel.add_with_caps("large", true, 20, true, true, true, 128000);
        let router = ModelRouter::new().with_default("small");
        let mut req = make_request(QueryType::QuerySystem, 0.9);
        req.execution_context = Some(crate::platform::model::outlet::types::ExecutionContext {
            retry_count: 0,
            max_tokens: None,
            temperature: None,
            capability_requirement: Some(CapabilityRequirement {
                requires_tool_calling: false,
                requires_structured_output: false,
                requires_vision: false,
                min_context_window: 8192,
            }),
        });
        assert_eq!(router.route(&req, &sel), Some("large".to_string()));
    }

    #[test]
    fn test_router_capability_no_match_falls_through() {
        let mut sel = TestSelector::new();
        sel.add_with_caps("no_tools", true, 10, false, false, false, 4096);
        let router = ModelRouter::new();
        let mut req = make_request(QueryType::QuerySystem, 0.9);
        req.execution_context = Some(crate::platform::model::outlet::types::ExecutionContext {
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
        assert!(router.route(&req, &sel).is_none());
    }

    // ── Rules 3+4: Enabled + priority ordering ────────────────────────

    #[test]
    fn test_router_disabled_provider_not_selected() {
        let mut sel = TestSelector::new();
        sel.add("disabled_provider", false, 1);
        sel.add("enabled_provider", true, 10);
        let router = ModelRouter::new().with_default("disabled_provider");
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert_eq!(router.route(&req, &sel), Some("enabled_provider".to_string()));
    }

    #[test]
    fn test_router_priority_ordering() {
        let mut sel = TestSelector::new();
        sel.add("low_priority", true, 100);
        sel.add("high_priority", true, 1);
        sel.add("medium_priority", true, 50);
        let router = ModelRouter::new();
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert_eq!(router.route(&req, &sel), Some("high_priority".to_string()));
    }

    #[test]
    fn test_router_priority_tiebreak_by_provider_id() {
        let mut sel = TestSelector::new();
        sel.add("b_provider", true, 10);
        sel.add("a_provider", true, 10);
        let router = ModelRouter::new();
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert_eq!(router.route(&req, &sel), Some("a_provider".to_string()));
    }

    // ── Rule 5: Existing fallback behavior ────────────────────────────

    #[test]
    fn test_router_default() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new().with_default("default_provider");
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert_eq!(router.route(&req, &sel), Some("default_provider".to_string()));
    }

    #[test]
    fn test_router_fallback_for_low_confidence() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new()
            .with_default("default_provider")
            .with_fallback("fallback_provider");
        let req = make_request(QueryType::Unknown, 0.1);
        assert_eq!(router.route(&req, &sel), Some("fallback_provider".to_string()));
    }

    #[test]
    fn test_router_query_type_routing() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new()
            .with_default("default_provider")
            .with_query_route(QueryType::QueryGraph, "graph_provider")
            .with_query_route(QueryType::QuerySession, "session_provider");
        let req = make_request(QueryType::QueryGraph, 0.9);
        assert_eq!(router.route(&req, &sel), Some("graph_provider".to_string()));
    }

    #[test]
    fn test_router_no_provider_registered() {
        let sel = TestSelector::new();
        let router = ModelRouter::new().with_default("unregistered_provider");
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert!(router.route(&req, &sel).is_none());
    }

    #[test]
    fn test_router_can_route() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new().with_default("default_provider");
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert!(router.can_route(&req, &sel));
    }

    #[test]
    fn test_router_can_route_false() {
        let sel = TestSelector::new();
        let router = ModelRouter::new();
        let req = make_request(QueryType::QuerySystem, 0.9);
        assert!(!router.can_route(&req, &sel));
    }

    #[test]
    fn test_router_deterministic_100_runs() {
        let sel = make_enabled_selector();
        let router = ModelRouter::new()
            .with_default("default_provider")
            .with_fallback("fallback_provider")
            .with_query_route(QueryType::QueryGraph, "graph_provider");
        let req = make_request(QueryType::QueryGraph, 0.9);
        let reference = router.route(&req, &sel);
        for _ in 0..100 {
            assert_eq!(router.route(&req, &sel), reference);
        }
    }

    #[test]
    fn test_router_list_enabled_sorted_priority() {
        let mut sel = TestSelector::new();
        sel.add("z_last", true, 100);
        sel.add("a_first", true, 1);
        sel.add("middle", true, 50);
        let list = sel.list_enabled_sorted();
        assert_eq!(list, vec!["a_first", "middle", "z_last"]);
    }

    #[test]
    fn test_router_list_enabled_excludes_disabled() {
        let mut sel = TestSelector::new();
        sel.add("enabled_a", true, 10);
        sel.add("disabled_x", false, 5);
        sel.add("enabled_b", true, 20);
        let list = sel.list_enabled_sorted();
        assert_eq!(list, vec!["enabled_a", "enabled_b"]);
    }
}
