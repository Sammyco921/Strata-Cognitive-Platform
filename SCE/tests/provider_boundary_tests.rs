/// Provider boundary verification tests.
///
/// These tests verify that providers are properly isolated from
/// other subsystems and that routing decisions are deterministic.

use strata_kill_test::platform::model::capability::tier::CapabilityTier;
use strata_kill_test::platform::model::providers::{
    HealthStatus, ProviderCapabilities, ProviderManager, ProviderSummary,
};

/// ProviderManager is isolated: it does not depend on kernel, triage,
/// cognition, or other subsystems.
#[test]
fn test_provider_manager_is_isolated() {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("test", "Test", ProviderCapabilities::light()), 10);
    assert_eq!(mgr.provider_count(), 1);
    assert_eq!(mgr.get("test").unwrap().name, "Test");
}

/// Capabilities are deterministic: same inputs produce same outputs.
#[test]
fn test_capabilities_are_deterministic() {
    let a = ProviderCapabilities::light();
    let b = ProviderCapabilities::light();
    assert_eq!(a, b);
    assert_eq!(a.supported_tier, CapabilityTier::Light);
    assert_eq!(a.max_context_window, 4096);
    assert_eq!(a.reasoning_strength_score, 3);
    assert!(!a.tool_call_support);

    let c = ProviderCapabilities::medium();
    let d = ProviderCapabilities::medium();
    assert_eq!(c, d);
    assert_eq!(c.supported_tier, CapabilityTier::Medium);
    assert_eq!(c.max_context_window, 16384);
    assert_eq!(c.reasoning_strength_score, 6);
    assert!(c.tool_call_support);

    let e = ProviderCapabilities::heavy();
    let f = ProviderCapabilities::heavy();
    assert_eq!(e, f);
    assert_eq!(e.supported_tier, CapabilityTier::Heavy);
    assert_eq!(e.max_context_window, 65536);
    assert_eq!(e.reasoning_strength_score, 10);
    assert!(e.tool_call_support);
}

/// Health is observational only — it never influences routing.
#[test]
fn test_health_is_observational_in_routing() {
    let mut mgr = ProviderManager::new();
    mgr.register(
        ProviderSummary::new("healthy", "Healthy", ProviderCapabilities::light()),
        10,
    );
    mgr.register(
        ProviderSummary::new("degraded", "Degraded", ProviderCapabilities::light()),
        5,
    );

    mgr.set_health(
        "degraded",
        strata_kill_test::platform::model::providers::ProviderHealth {
            status: HealthStatus::Down,
            latency_ms: 5000,
            last_checked: "now".into(),
        },
    );

    // Health does NOT affect list_enabled_sorted — degraded is still in list
    let enabled = mgr.list_enabled_sorted();
    assert_eq!(enabled.len(), 2);
    assert!(enabled.iter().any(|p| p.id == "degraded"));

    // Health does NOT affect list_enabled_for_tier
    let for_tier = mgr.list_enabled_for_tier(&CapabilityTier::Light);
    assert_eq!(for_tier.len(), 2);

    // Health does NOT affect is_enabled
    assert!(mgr.is_enabled("degraded"));
}

/// ProviderManager does not expose internal mutation methods
/// through its public API beyond the intended interface.
#[test]
fn test_provider_manager_api_is_limited() {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("a", "A", ProviderCapabilities::light()), 10);

    // Can get, set priority, set enabled, set health.
    assert!(mgr.get("a").is_some());
    mgr.set_priority("a", 99);
    mgr.set_enabled("a", false);
    mgr.set_health(
        "a",
        strata_kill_test::platform::model::providers::ProviderHealth {
            status: HealthStatus::Ok,
            latency_ms: 0,
            last_checked: "".into(),
        },
    );

    // Cannot directly mutate provider internals through ProviderManager
    // (no set_capabilities, no set_name — these are set at registration)
    assert_eq!(mgr.get("a").unwrap().name, "A");
    assert!(!mgr.is_enabled("a"));
}

/// Metrs_capability is purely deterministic: no external state affects it.
#[test]
fn test_meets_capability_is_pure() {
    let light = ProviderCapabilities::light();
    let medium = ProviderCapabilities::medium();
    let heavy = ProviderCapabilities::heavy();

    for _ in 0..100 {
        assert!(light.meets(&CapabilityTier::Light));
        assert!(!light.meets(&CapabilityTier::Medium));
        assert!(!light.meets(&CapabilityTier::Heavy));

        assert!(medium.meets(&CapabilityTier::Light));
        assert!(medium.meets(&CapabilityTier::Medium));
        assert!(!medium.meets(&CapabilityTier::Heavy));

        assert!(heavy.meets(&CapabilityTier::Light));
        assert!(heavy.meets(&CapabilityTier::Medium));
        assert!(heavy.meets(&CapabilityTier::Heavy));
    }
}

/// Disabled providers are excluded from routing.
#[test]
fn test_disabled_providers_excluded_from_routing() {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("a", "A", ProviderCapabilities::light()), 10);
    mgr.register(ProviderSummary::new("b", "B", ProviderCapabilities::light()), 5);
    mgr.set_enabled("b", false);

    // list_enabled_sorted only returns enabled providers
    let enabled = mgr.list_enabled_sorted();
    assert_eq!(enabled.len(), 1);
    assert_eq!(enabled[0].id, "a");

    // list_enabled_for_tier also respects enabled
    let for_tier = mgr.list_enabled_for_tier(&CapabilityTier::Light);
    assert_eq!(for_tier.len(), 1);
    assert_eq!(for_tier[0].id, "a");
}

/// ProviderSummary equality is based on all fields.
#[test]
fn test_provider_summary_equality() {
    let a = ProviderSummary::new("id", "Name", ProviderCapabilities::light());
    let b = ProviderSummary::new("id", "Name", ProviderCapabilities::light());
    assert_eq!(a, b);

    let c = ProviderSummary::new("other", "Name", ProviderCapabilities::light());
    assert_ne!(a, c);
}

/// Multiple providers at the same tier are returned in deterministic order.
#[test]
fn test_same_tier_deterministic_ordering() {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("c", "C", ProviderCapabilities::light()), 10);
    mgr.register(ProviderSummary::new("a", "A", ProviderCapabilities::light()), 10);
    mgr.register(ProviderSummary::new("b", "B", ProviderCapabilities::light()), 10);

    let sorted = mgr.list_enabled_sorted();
    assert_eq!(sorted[0].id, "a");
    assert_eq!(sorted[1].id, "b");
    assert_eq!(sorted[2].id, "c");
}

/// Priority does not affect capability matching.
#[test]
fn test_priority_independent_of_capability() {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("low", "Low", ProviderCapabilities::light()), 1);
    mgr.register(ProviderSummary::new("high", "High", ProviderCapabilities::light()), 100);

    assert!(mgr.meets_capability("low", &CapabilityTier::Light));
    assert!(mgr.meets_capability("high", &CapabilityTier::Light));
}
