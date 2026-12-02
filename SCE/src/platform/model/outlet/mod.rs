pub mod router;

use crate::platform::model::capability::profile::CapabilityProfile;
use crate::platform::model::capability::tier::CapabilityTier;
use crate::platform::model::outlet::router::ProviderSelector;
use crate::platform::model::providers::ProviderManager;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
pub struct ModelRequest {
    pub query: String,
    pub capability_profile: Option<CapabilityProfile>,
}

impl ModelRequest {
    pub fn new(query: impl Into<String>) -> Self {
        ModelRequest {
            query: query.into(),
            capability_profile: None,
        }
    }

    pub fn with_profile(query: impl Into<String>, profile: CapabilityProfile) -> Self {
        ModelRequest {
            query: query.into(),
            capability_profile: Some(profile),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ResponseMetadata {
    pub provider_id: String,
    pub latency_ms: u64,
    pub selected_tier: Option<CapabilityTier>,
    pub routing_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CanonicalModelResponse {
    pub content: String,
    pub provider_id: String,
    pub metadata: ResponseMetadata,
}

impl CanonicalModelResponse {
    pub fn new(content: impl Into<String>, provider_id: impl Into<String>) -> Self {
        let content = content.into();
        let provider_id = provider_id.into();
        CanonicalModelResponse {
            provider_id: provider_id.clone(),
            content,
            metadata: ResponseMetadata {
                provider_id,
                latency_ms: 0,
                selected_tier: None,
                routing_reason: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutletError {
    NoProviderAvailable(String),
    RouterFailed(String),
}

#[derive(Debug)]
pub struct ModelOutlet {
    provider_manager: Arc<ProviderManager>,
    router: Box<dyn ProviderSelector>,
}

impl ModelOutlet {
    pub fn new(
        provider_manager: Arc<ProviderManager>,
        router: Box<dyn ProviderSelector>,
    ) -> Self {
        ModelOutlet {
            provider_manager,
            router,
        }
    }

    pub fn route(&self, request: ModelRequest) -> Result<CanonicalModelResponse, OutletError> {
        let provider_id = self
            .router
            .select(&request)
            .ok_or_else(|| OutletError::NoProviderAvailable("no provider matched".into()))?;

        let summary = self
            .provider_manager
            .get(&provider_id)
            .ok_or_else(|| OutletError::RouterFailed("router returned unknown provider".into()))?;

        let tier = request
            .capability_profile
            .as_ref()
            .map(|p| p.tier.clone());

        Ok(CanonicalModelResponse {
            content: format!("(demo mode via {}) You said: {}", summary.id, request.query),
            provider_id: summary.id.clone(),
            metadata: ResponseMetadata {
                provider_id: summary.id.clone(),
                latency_ms: summary.health.latency_ms,
                selected_tier: tier,
                routing_reason: Some(format!("selected via priority {}", summary.id)),
            },
        })
    }

    pub fn provider_manager(&self) -> &ProviderManager {
        &self.provider_manager
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::capability::profile::ContextWindowClass;
    use crate::platform::model::capability::tier::CapabilityTier;
    use crate::platform::model::outlet::router::ModelRouter;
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

    #[test]
    fn test_outlet_route_basic() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr.clone());
        let outlet = ModelOutlet::new(mgr.clone(), Box::new(router));

        let request = ModelRequest::new("hello");
        let response = outlet.route(request).unwrap();
        assert_eq!(response.provider_id, "claude");
        assert!(response.content.contains("hello"));
    }

    #[test]
    fn test_outlet_route_with_profile() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr.clone());
        let outlet = ModelOutlet::new(mgr.clone(), Box::new(router));

        let profile = CapabilityProfile {
            tier: CapabilityTier::Light,
            latency_budget_ms: 100,
            reasoning_depth: 3,
            tool_support: false,
            context_window_class: ContextWindowClass::Small,
            downgrade_allowed: false,
        };
        let request = ModelRequest::with_profile("hello", profile);
        let response = outlet.route(request).unwrap();
        assert_eq!(response.provider_id, "ollama");
    }

    #[test]
    fn test_outlet_no_provider() {
        let mgr = Arc::new(ProviderManager::new());
        let router = ModelRouter::new(mgr.clone());
        let outlet = ModelOutlet::new(mgr, Box::new(router));

        let request = ModelRequest::new("hello");
        let result = outlet.route(request);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            OutletError::NoProviderAvailable("no provider matched".into())
        );
    }

    #[test]
    fn test_outlet_determinism_100_runs() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr.clone());
        let outlet = ModelOutlet::new(mgr.clone(), Box::new(router));

        let request = ModelRequest::new("hello");
        let first = outlet.route(request.clone()).unwrap();
        for _ in 0..100 {
            let response = outlet.route(request.clone()).unwrap();
            assert_eq!(response.provider_id, first.provider_id);
            assert_eq!(response.metadata.routing_reason, first.metadata.routing_reason);
        }
    }

    #[test]
    fn test_outlet_passes_profile_to_router() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr.clone());
        let outlet = ModelOutlet::new(mgr.clone(), Box::new(router));

        let profile = CapabilityProfile {
            tier: CapabilityTier::Heavy,
            latency_budget_ms: 5000,
            reasoning_depth: 8,
            tool_support: true,
            context_window_class: ContextWindowClass::Large,
            downgrade_allowed: true,
        };
        let request = ModelRequest::with_profile("complex query", profile);
        let response = outlet.route(request).unwrap();
        assert_eq!(response.provider_id, "claude");
        assert_eq!(response.metadata.selected_tier, Some(CapabilityTier::Heavy));
    }
}
