/// Provider integration tests.
///
/// Verifies the full ConfigStore → ProviderManager → Router → Outlet chain
/// using deterministic test providers (no real HTTP calls).

use strata_kill_test::platform::model::capability::profile::CapabilityProfile;
use strata_kill_test::platform::model::capability::tier::CapabilityTier;
use strata_kill_test::platform::model::config::{ProviderConfig, ProviderConfigStore};
use strata_kill_test::platform::model::outlet::router::ModelRouter;
use strata_kill_test::platform::model::outlet::{ModelOutlet, ModelRequest};
use strata_kill_test::platform::model::providers::{
    ProviderCapabilities, ProviderManager,
};
use std::sync::Arc;

fn make_configs() -> Vec<ProviderConfig> {
    vec![
        ProviderConfig {
            id: "ollama".into(),
            name: "Ollama".into(),
            enabled: true,
            priority: 10,
            capabilities: ProviderCapabilities::light(),
        },
        ProviderConfig {
            id: "openai".into(),
            name: "OpenAI".into(),
            enabled: true,
            priority: 20,
            capabilities: ProviderCapabilities::medium(),
        },
        ProviderConfig {
            id: "claude".into(),
            name: "Claude".into(),
            enabled: true,
            priority: 30,
            capabilities: ProviderCapabilities::heavy(),
        },
    ]
}

fn build_chain(configs: Vec<ProviderConfig>) -> ModelOutlet {
    let mut store = ProviderConfigStore::new();
    for cfg in configs {
        store.register(cfg);
    }

    let mut manager = ProviderManager::new();
    store.apply_to(&mut manager);
    let manager = Arc::new(manager);

    let router = ModelRouter::new(manager.clone());
    ModelOutlet::new(manager, Box::new(router))
}

/// Full chain: ConfigStore → ProviderManager → Router → Outlet
/// produces a valid response for a basic request.
#[test]
fn test_full_chain_basic_request() {
    let outlet = build_chain(make_configs());
    let request = ModelRequest::new("hello");
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "claude");
    assert!(response.content.contains("hello"));
}

/// Full chain with Light capability profile selects the Light provider.
#[test]
fn test_full_chain_light_profile() {
    let outlet = build_chain(make_configs());
    let profile = CapabilityProfile::light();
    let request = ModelRequest::with_profile("hello", profile);
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "ollama");
}

/// Full chain with Medium capability profile selects the Medium provider.
#[test]
fn test_full_chain_medium_profile() {
    let outlet = build_chain(make_configs());
    let profile = CapabilityProfile::medium();
    let request = ModelRequest::with_profile("hello", profile);
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "openai");
}

/// Full chain with Heavy capability profile selects the Heavy provider.
#[test]
fn test_full_chain_heavy_profile() {
    let outlet = build_chain(make_configs());
    let profile = CapabilityProfile::heavy();
    let request = ModelRequest::with_profile("hello", profile);
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "claude");
}

/// Empty store → empty manager → no providers → error.
#[test]
fn test_empty_chain_returns_error() {
    let outlet = build_chain(vec![]);
    let request = ModelRequest::new("hello");
    let result = outlet.route(request);
    assert!(result.is_err());
}

/// Disabling a provider via config propagates through the chain.
#[test]
fn test_disabled_provider_not_routed() {
    let mut configs = make_configs();
    configs[0].enabled = false; // disable ollama

    let outlet = build_chain(configs);
    let profile = CapabilityProfile::light();
    let request = ModelRequest::with_profile("hello", profile);
    // No Light provider enabled → escalate up → Medium (openai)
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "openai");
}

/// All providers disabled → error.
#[test]
fn test_all_disabled_returns_error() {
    let mut configs = make_configs();
    for cfg in &mut configs {
        cfg.enabled = false;
    }
    let outlet = build_chain(configs);
    let request = ModelRequest::new("hello");
    let result = outlet.route(request);
    assert!(result.is_err());
}

/// ConfigStore → Manager → Router → Outlet chain is deterministic.
#[test]
fn test_chain_determinism_100_runs() {
    let outlet = build_chain(make_configs());
    let request = ModelRequest::new("hello");
    let first = outlet.route(request.clone()).unwrap();

    for _ in 0..100 {
        let response = outlet.route(request.clone()).unwrap();
        assert_eq!(response.provider_id, first.provider_id);
        assert_eq!(response.content, first.content);
    }
}

/// Different priority configs affect provider selection.
#[test]
fn test_priority_affects_selection() {
    let mut configs = make_configs();
    // Give ollama highest priority
    configs[0].priority = 100;
    configs[1].priority = 50;
    configs[2].priority = 10;

    let outlet = build_chain(configs);
    let request = ModelRequest::new("hello");
    let response = outlet.route(request).unwrap();
    // Without profile: highest priority (ollama) wins
    assert_eq!(response.provider_id, "ollama");
}

/// Response metadata includes selected tier and routing reason.
#[test]
fn test_response_metadata_includes_tier() {
    let outlet = build_chain(make_configs());
    let profile = CapabilityProfile::light();
    let request = ModelRequest::with_profile("hello", profile);
    let response = outlet.route(request).unwrap();

    assert_eq!(response.metadata.selected_tier, Some(CapabilityTier::Light));
    assert!(response.metadata.routing_reason.is_some());
}

/// Escalation chain works: Heavy requested → none → Medium → then Light.
#[test]
fn test_escalation_fallback_chain() {
    let mut configs = make_configs();
    // Keep only Light provider
    configs[0].enabled = true;
    configs[1].enabled = false;
    configs[2].enabled = false;

    let outlet = build_chain(configs);
    let mut profile = CapabilityProfile::heavy();
    profile.downgrade_allowed = true;
    let request = ModelRequest::with_profile("hello", profile);
    let response = outlet.route(request).unwrap();
    assert_eq!(response.provider_id, "ollama");
}

/// Exact same inputs produce exact same outputs across 100 iterations.
#[test]
fn test_identical_inputs_identical_outputs() {
    let configs = make_configs();
    let outlet_a = build_chain(configs.clone());
    let outlet_b = build_chain(configs);

    let profile = CapabilityProfile::medium();
    let request = ModelRequest::with_profile("determinism test", profile);

    let response_a = outlet_a.route(request.clone()).unwrap();
    for _ in 0..100 {
        let response_b = outlet_b.route(request.clone()).unwrap();
        assert_eq!(response_a.provider_id, response_b.provider_id);
        assert_eq!(response_a.content, response_b.content);
        assert_eq!(response_a.metadata.selected_tier, response_b.metadata.selected_tier);
        assert_eq!(response_a.metadata.routing_reason, response_b.metadata.routing_reason);
    }
}
