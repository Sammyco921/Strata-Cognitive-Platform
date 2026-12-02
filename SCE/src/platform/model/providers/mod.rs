use crate::platform::model::capability::tier::CapabilityTier;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderCapabilities {
    pub supported_tier: CapabilityTier,
    pub max_context_window: u64,
    pub reasoning_strength_score: u8,
    pub tool_call_support: bool,
}

impl ProviderCapabilities {
    pub fn light() -> Self {
        ProviderCapabilities {
            supported_tier: CapabilityTier::Light,
            max_context_window: 4096,
            reasoning_strength_score: 3,
            tool_call_support: false,
        }
    }

    pub fn medium() -> Self {
        ProviderCapabilities {
            supported_tier: CapabilityTier::Medium,
            max_context_window: 16384,
            reasoning_strength_score: 6,
            tool_call_support: true,
        }
    }

    pub fn heavy() -> Self {
        ProviderCapabilities {
            supported_tier: CapabilityTier::Heavy,
            max_context_window: 65536,
            reasoning_strength_score: 10,
            tool_call_support: true,
        }
    }

    pub fn meets(&self, tier: &CapabilityTier) -> bool {
        self.supported_tier >= *tier
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum HealthStatus {
    Ok,
    Degraded,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderHealth {
    pub status: HealthStatus,
    pub latency_ms: u64,
    pub last_checked: String,
}

impl ProviderHealth {
    pub fn ok() -> Self {
        ProviderHealth {
            status: HealthStatus::Ok,
            latency_ms: 0,
            last_checked: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderSummary {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub capabilities: ProviderCapabilities,
    pub health: ProviderHealth,
}

impl ProviderSummary {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        capabilities: ProviderCapabilities,
    ) -> Self {
        ProviderSummary {
            id: id.into(),
            name: name.into(),
            enabled: true,
            capabilities,
            health: ProviderHealth::ok(),
        }
    }
}

#[derive(Debug)]
pub struct ProviderManager {
    providers: BTreeMap<String, ProviderSummary>,
    priorities: BTreeMap<String, u32>,
}

impl ProviderManager {
    pub fn new() -> Self {
        ProviderManager {
            providers: BTreeMap::new(),
            priorities: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, summary: ProviderSummary, priority: u32) {
        let id = summary.id.clone();
        self.priorities.insert(id.clone(), priority);
        self.providers.insert(id, summary);
    }

    pub fn get(&self, id: &str) -> Option<&ProviderSummary> {
        self.providers.get(id)
    }

    pub fn get_priority(&self, id: &str) -> Option<u32> {
        self.priorities.get(id).copied()
    }

    pub fn set_priority(&mut self, id: &str, priority: u32) {
        self.priorities.insert(id.to_string(), priority);
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(p) = self.providers.get_mut(id) {
            p.enabled = enabled;
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.providers.get(id).map(|p| p.enabled).unwrap_or(false)
    }

    pub fn meets_capability(&self, id: &str, tier: &CapabilityTier) -> bool {
        self.providers
            .get(id)
            .map(|p| p.capabilities.meets(tier))
            .unwrap_or(false)
    }

    pub fn list_enabled_sorted(&self) -> Vec<&ProviderSummary> {
        let mut sorted: Vec<&ProviderSummary> = self
            .providers
            .values()
            .filter(|p| p.enabled)
            .collect();
        sorted.sort_by(|a, b| {
            let pa = self.priorities.get(&a.id).copied().unwrap_or(50);
            let pb = self.priorities.get(&b.id).copied().unwrap_or(50);
            pb.cmp(&pa).then_with(|| a.id.cmp(&b.id))
        });
        sorted
    }

    pub fn list_enabled_for_tier(&self, tier: &CapabilityTier) -> Vec<&ProviderSummary> {
        let mut sorted: Vec<&ProviderSummary> = self
            .providers
            .values()
            .filter(|p| p.enabled && p.capabilities.meets(tier))
            .collect();
        sorted.sort_by(|a, b| {
            let pa = self.priorities.get(&a.id).copied().unwrap_or(50);
            let pb = self.priorities.get(&b.id).copied().unwrap_or(50);
            pb.cmp(&pa).then_with(|| a.id.cmp(&b.id))
        });
        sorted
    }

    pub fn list_enabled_at_tier(&self, tier: &CapabilityTier) -> Vec<&ProviderSummary> {
        let mut sorted: Vec<&ProviderSummary> = self
            .providers
            .values()
            .filter(|p| p.enabled && p.capabilities.supported_tier == *tier)
            .collect();
        sorted.sort_by(|a, b| {
            let pa = self.priorities.get(&a.id).copied().unwrap_or(50);
            let pb = self.priorities.get(&b.id).copied().unwrap_or(50);
            pb.cmp(&pa).then_with(|| a.id.cmp(&b.id))
        });
        sorted
    }

    pub fn all_providers(&self) -> Vec<&ProviderSummary> {
        self.providers.values().collect()
    }

    pub fn provider_count(&self) -> usize {
        self.providers.len()
    }

    pub fn set_health(&mut self, id: &str, health: ProviderHealth) {
        if let Some(p) = self.providers.get_mut(id) {
            p.health = health;
        }
    }
}

impl Default for ProviderManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::capability::tier::CapabilityTier;

    fn make_light(id: &str) -> ProviderSummary {
        ProviderSummary::new(id, id, ProviderCapabilities::light())
    }

    fn make_medium(id: &str) -> ProviderSummary {
        ProviderSummary::new(id, id, ProviderCapabilities::medium())
    }

    fn make_heavy(id: &str) -> ProviderSummary {
        ProviderSummary::new(id, id, ProviderCapabilities::heavy())
    }

    #[test]
    fn test_register_and_get() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("ollama"), 10);
        assert!(mgr.get("ollama").is_some());
        assert_eq!(mgr.provider_count(), 1);
    }

    #[test]
    fn test_get_priority() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 5);
        mgr.register(make_medium("b"), 10);
        assert_eq!(mgr.get_priority("a"), Some(5));
        assert_eq!(mgr.get_priority("b"), Some(10));
        assert_eq!(mgr.get_priority("nonexistent"), None);
    }

    #[test]
    fn test_set_priority_updates_order() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 5);
        mgr.register(make_medium("b"), 10);
        let sorted = mgr.list_enabled_sorted();
        assert_eq!(sorted[0].id, "b");
        assert_eq!(sorted[1].id, "a");

        mgr.set_priority("a", 20);
        let sorted = mgr.list_enabled_sorted();
        assert_eq!(sorted[0].id, "a");
        assert_eq!(sorted[1].id, "b");
    }

    #[test]
    fn test_enabled_filtering() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 10);
        mgr.register(make_light("b"), 5);
        mgr.set_enabled("b", false);

        let sorted = mgr.list_enabled_sorted();
        assert_eq!(sorted.len(), 1);
        assert_eq!(sorted[0].id, "a");
    }

    #[test]
    fn test_is_enabled() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 10);
        assert!(mgr.is_enabled("a"));
        mgr.set_enabled("a", false);
        assert!(!mgr.is_enabled("a"));
        assert!(!mgr.is_enabled("nonexistent"));
    }

    #[test]
    fn test_meets_capability() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("light"), 10);
        mgr.register(make_medium("medium"), 10);
        mgr.register(make_heavy("heavy"), 10);

        assert!(mgr.meets_capability("light", &CapabilityTier::Light));
        assert!(!mgr.meets_capability("light", &CapabilityTier::Medium));
        assert!(!mgr.meets_capability("light", &CapabilityTier::Heavy));

        assert!(mgr.meets_capability("medium", &CapabilityTier::Light));
        assert!(mgr.meets_capability("medium", &CapabilityTier::Medium));
        assert!(!mgr.meets_capability("medium", &CapabilityTier::Heavy));

        assert!(mgr.meets_capability("heavy", &CapabilityTier::Light));
        assert!(mgr.meets_capability("heavy", &CapabilityTier::Medium));
        assert!(mgr.meets_capability("heavy", &CapabilityTier::Heavy));
    }

    #[test]
    fn test_list_enabled_for_tier() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("light"), 10);
        mgr.register(make_medium("medium"), 5);
        mgr.register(make_heavy("heavy"), 1);

        let light = mgr.list_enabled_for_tier(&CapabilityTier::Light);
        assert_eq!(light.len(), 3);

        let medium = mgr.list_enabled_for_tier(&CapabilityTier::Medium);
        assert_eq!(medium.len(), 2);
        assert_eq!(medium[0].id, "medium");
        assert_eq!(medium[1].id, "heavy");

        let heavy = mgr.list_enabled_for_tier(&CapabilityTier::Heavy);
        assert_eq!(heavy.len(), 1);
        assert_eq!(heavy[0].id, "heavy");
    }

    #[test]
    fn test_tiebreak_by_id() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("b"), 10);
        mgr.register(make_light("a"), 10);
        mgr.register(make_light("c"), 10);
        let sorted = mgr.list_enabled_sorted();
        assert_eq!(sorted[0].id, "a");
        assert_eq!(sorted[1].id, "b");
        assert_eq!(sorted[2].id, "c");
    }

    #[test]
    fn test_health_is_observational() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 10);
        mgr.set_health("a", ProviderHealth {
            status: HealthStatus::Down,
            latency_ms: 999,
            last_checked: "now".into(),
        });
        assert!(mgr.is_enabled("a"));
        assert_eq!(mgr.list_enabled_sorted().len(), 1);
        assert_eq!(mgr.get("a").unwrap().health.status, HealthStatus::Down);
    }

    #[test]
    fn test_list_enabled_sorted_100_runs_deterministic() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("z"), 1);
        mgr.register(make_medium("m"), 5);
        mgr.register(make_heavy("a"), 10);
        mgr.register(make_light("b"), 10);

        let first = mgr.list_enabled_sorted();
        for _ in 0..100 {
            let current = mgr.list_enabled_sorted();
            assert_eq!(first.len(), current.len());
            for (a, b) in first.iter().zip(current.iter()) {
                assert_eq!(a.id, b.id);
            }
        }
    }

    #[test]
    fn test_priority_determinism_100_runs() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 10);
        mgr.register(make_medium("b"), 5);
        mgr.register(make_heavy("c"), 1);

        let first_pa = mgr.get_priority("a");
        let first_pb = mgr.get_priority("b");
        let first_pc = mgr.get_priority("c");

        for _ in 0..100 {
            assert_eq!(mgr.get_priority("a"), first_pa);
            assert_eq!(mgr.get_priority("b"), first_pb);
            assert_eq!(mgr.get_priority("c"), first_pc);
        }
    }

    #[test]
    fn test_meets_capability_determinism_100_runs() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("light"), 10);
        mgr.register(make_medium("medium"), 10);
        mgr.register(make_heavy("heavy"), 10);

        for _ in 0..100 {
            assert!(mgr.meets_capability("light", &CapabilityTier::Light));
            assert!(!mgr.meets_capability("light", &CapabilityTier::Medium));
            assert!(mgr.meets_capability("medium", &CapabilityTier::Medium));
            assert!(mgr.meets_capability("heavy", &CapabilityTier::Heavy));
        }
    }

    #[test]
    fn test_is_enabled_determinism_100_runs() {
        let mut mgr = ProviderManager::new();
        mgr.register(make_light("a"), 10);
        mgr.set_enabled("a", false);

        for _ in 0..100 {
            assert!(!mgr.is_enabled("a"));
        }
    }
}
