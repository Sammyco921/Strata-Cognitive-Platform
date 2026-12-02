use crate::platform::model::capability::profile::CapabilityProfile;
use crate::platform::model::capability::tier::CapabilityTier;
use crate::platform::model::outlet::ModelRequest;
use crate::platform::model::providers::ProviderManager;
use std::fmt::Debug;
use std::sync::Arc;

pub trait ProviderSelector: Debug + Send + Sync {
    fn select(&self, request: &ModelRequest) -> Option<String>;
}

#[derive(Debug)]
pub struct ModelRouter {
    provider_manager: Arc<ProviderManager>,
}

impl ModelRouter {
    pub fn new(provider_manager: Arc<ProviderManager>) -> Self {
        ModelRouter { provider_manager }
    }

    /// Select a provider based on the request's capability profile.
    ///
    /// Deterministic routing rules:
    ///
    /// 1. If request has a CapabilityProfile, use it to determine required tier.
    /// 2. If tool_call_required → require Medium or Heavy.
    /// 3. If latency_budget < threshold → prefer Light.
    /// 4. If confidence < 0.5 → escalate tier requirement by +1.
    /// 5. If target tier unavailable → fallback Medium → Light.
    /// 6. Within each tier: enabled, priority (high wins), BTreeMap id tiebreak.
    /// 7. If no profile: use default priority ordering (all enabled).
    fn select_with_profile(&self, profile: &CapabilityProfile) -> Option<String> {
        let required_tier = self.resolve_tier(profile);

        let exact = self.provider_manager.list_enabled_at_tier(&required_tier);
        if !exact.is_empty() {
            return Some(exact[0].id.clone());
        }

        for higher in CapabilityTier::all() {
            if higher > required_tier {
                let at = self.provider_manager.list_enabled_at_tier(&higher);
                if !at.is_empty() {
                    return Some(at[0].id.clone());
                }
            }
        }

        if profile.downgrade_allowed {
            for lower in CapabilityTier::all() {
                if lower < required_tier {
                    let at = self.provider_manager.list_enabled_at_tier(&lower);
                    if !at.is_empty() {
                        return Some(at[0].id.clone());
                    }
                }
            }
        }

        None
    }

    fn resolve_tier(&self, profile: &CapabilityProfile) -> CapabilityTier {
        let mut tier = profile.tier.clone();

        if profile.latency_budget_ms < 200 && tier != CapabilityTier::Light {
            tier = CapabilityTier::Light;
        }

        if profile.reasoning_depth >= 7 && tier < CapabilityTier::Heavy {
            tier = match tier {
                CapabilityTier::Light => CapabilityTier::Medium,
                CapabilityTier::Medium => CapabilityTier::Heavy,
                CapabilityTier::Heavy => CapabilityTier::Heavy,
            };
        }

        if profile.tool_support && tier < CapabilityTier::Medium {
            tier = CapabilityTier::Medium;
        }

        tier
    }
}

impl ProviderSelector for ModelRouter {
    fn select(&self, request: &ModelRequest) -> Option<String> {
        match &request.capability_profile {
            Some(profile) => self.select_with_profile(profile),
            None => {
                let providers = self.provider_manager.list_enabled_sorted();
                providers.into_iter().map(|p| p.id.clone()).next()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::capability::profile::ContextWindowClass;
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

    fn light_profile() -> CapabilityProfile {
        CapabilityProfile {
            tier: CapabilityTier::Light,
            latency_budget_ms: 100,
            reasoning_depth: 3,
            tool_support: false,
            context_window_class: ContextWindowClass::Small,
            downgrade_allowed: false,
        }
    }

    fn medium_profile() -> CapabilityProfile {
        CapabilityProfile {
            tier: CapabilityTier::Medium,
            latency_budget_ms: 500,
            reasoning_depth: 5,
            tool_support: true,
            context_window_class: ContextWindowClass::Medium,
            downgrade_allowed: false,
        }
    }

    fn heavy_profile() -> CapabilityProfile {
        CapabilityProfile {
            tier: CapabilityTier::Heavy,
            latency_budget_ms: 2000,
            reasoning_depth: 9,
            tool_support: true,
            context_window_class: ContextWindowClass::Large,
            downgrade_allowed: true,
        }
    }

    #[test]
    fn test_select_by_tier_light() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::with_profile("hello", light_profile());
        let selected = router.select(&request);
        assert_eq!(selected, Some("ollama".to_string()));
    }

    #[test]
    fn test_select_by_tier_medium() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::with_profile("hello", medium_profile());
        let selected = router.select(&request);
        assert_eq!(selected, Some("openai".to_string()));
    }

    #[test]
    fn test_select_by_tier_heavy() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::with_profile("hello", heavy_profile());
        let selected = router.select(&request);
        assert_eq!(selected, Some("claude".to_string()));
    }

    #[test]
    fn test_select_default_no_profile() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::new("hello");
        let selected = router.select(&request);
        assert_eq!(selected, Some("claude".to_string()));
    }

    #[test]
    fn test_no_provider_for_tier_without_escalation() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("light", "Light", ProviderCapabilities::light()),
            10,
        );
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let mut profile = heavy_profile();
        profile.downgrade_allowed = false;
        let request = ModelRequest::with_profile("hello", profile);
        let selected = router.select(&request);
        assert_eq!(selected, None);
    }

    #[test]
    fn test_fallback_heavy_to_medium() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let mut profile = heavy_profile();
        profile.downgrade_allowed = true;
        let request = ModelRequest::with_profile("hello", profile);
        let selected = router.select(&request);
        assert_eq!(selected, Some("openai".to_string()));
    }

    #[test]
    fn test_tool_support_escalates_light_to_medium() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let mut profile = light_profile();
        profile.tool_support = true;
        let request = ModelRequest::with_profile("hello", profile);
        let selected = router.select(&request);
        assert_eq!(selected, Some("openai".to_string()));
    }

    #[test]
    fn test_latency_budget_prefers_light() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let mut profile = medium_profile();
        profile.latency_budget_ms = 50;
        profile.tool_support = false;
        let request = ModelRequest::with_profile("hello", profile);
        let selected = router.select(&request);
        assert_eq!(selected, Some("ollama".to_string()));
    }

    #[test]
    fn test_deep_reasoning_escalates_to_heavy() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        mgr.register(
            ProviderSummary::new("claude", "Claude", ProviderCapabilities::heavy()),
            30,
        );
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let mut profile = medium_profile();
        profile.reasoning_depth = 8;
        let request = ModelRequest::with_profile("hello", profile);
        let selected = router.select(&request);
        assert_eq!(selected, Some("claude".to_string()));
    }

    #[test]
    fn test_routing_determinism_100_runs_per_tier() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);

        let cases = vec![
            ("light", light_profile()),
            ("medium", medium_profile()),
            ("heavy", heavy_profile()),
        ];

        for (_name, profile) in cases {
            let request = ModelRequest::with_profile("test", profile);
            let first = router.select(&request);
            for _ in 0..100 {
                assert_eq!(router.select(&request), first);
            }
        }
    }

    #[test]
    fn test_identical_request_identical_provider() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::with_profile("hello", light_profile());
        let first = router.select(&request);
        for _ in 0..100 {
            let request = ModelRequest::with_profile("hello", light_profile());
            assert_eq!(router.select(&request), first);
        }
    }

    #[test]
    fn test_identical_profile_identical_tier() {
        let mgr = make_manager();
        let router = ModelRouter::new(mgr);
        let profile = light_profile();
        let request = ModelRequest::with_profile("hello", profile.clone());
        let first = router.select(&request);
        for _ in 0..100 {
            let request = ModelRequest::with_profile("hello", profile.clone());
            assert_eq!(router.select(&request), first);
        }
    }

    #[test]
    fn test_disabled_provider_not_selected() {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        mgr.set_enabled("ollama", false);
        let mgr = Arc::new(mgr);
        let router = ModelRouter::new(mgr);
        let request = ModelRequest::new("hello");
        assert_eq!(router.select(&request), None);
    }
}
