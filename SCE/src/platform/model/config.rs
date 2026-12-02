use crate::platform::model::providers::{ProviderCapabilities, ProviderManager, ProviderSummary};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub priority: u32,
    pub capabilities: ProviderCapabilities,
}

#[derive(Debug)]
pub struct ProviderConfigStore {
    configs: BTreeMap<String, ProviderConfig>,
}

impl ProviderConfigStore {
    pub fn new() -> Self {
        ProviderConfigStore {
            configs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, config: ProviderConfig) {
        let id = config.id.clone();
        self.configs.insert(id, config);
    }

    pub fn get(&self, id: &str) -> Option<&ProviderConfig> {
        self.configs.get(id)
    }

    pub fn all_configs(&self) -> Vec<&ProviderConfig> {
        self.configs.values().collect()
    }

    pub fn apply_to(&self, manager: &mut ProviderManager) {
        for config in self.configs.values() {
            let summary = ProviderSummary {
                id: config.id.clone(),
                name: config.name.clone(),
                enabled: config.enabled,
                capabilities: config.capabilities.clone(),
                health: crate::platform::model::providers::ProviderHealth::ok(),
            };
            manager.register(summary, config.priority);
        }
    }

    pub fn len(&self) -> usize {
        self.configs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.configs.is_empty()
    }
}

impl Default for ProviderConfigStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::capability::tier::CapabilityTier;

    fn light_config(id: &str) -> ProviderConfig {
        ProviderConfig {
            id: id.to_string(),
            name: id.to_string(),
            enabled: true,
            priority: 10,
            capabilities: ProviderCapabilities {
                supported_tier: CapabilityTier::Light,
                max_context_window: 4096,
                reasoning_strength_score: 3,
                tool_call_support: false,
            },
        }
    }

    #[test]
    fn test_config_store_register() {
        let mut store = ProviderConfigStore::new();
        store.register(light_config("ollama"));
        assert_eq!(store.len(), 1);
        assert!(store.get("ollama").is_some());
    }

    #[test]
    fn test_apply_to_manager() {
        let mut store = ProviderConfigStore::new();
        store.register(light_config("ollama"));
        store.register(light_config("openai"));

        let mut manager = ProviderManager::new();
        store.apply_to(&mut manager);
        assert_eq!(manager.provider_count(), 2);
        assert!(manager.get("ollama").is_some());
        assert!(manager.get("openai").is_some());
    }

    #[test]
    fn test_apply_preserves_enabled_and_priority() {
        let mut store = ProviderConfigStore::new();
        let mut config = light_config("ollama");
        config.enabled = false;
        config.priority = 99;
        store.register(config);

        let mut manager = ProviderManager::new();
        store.apply_to(&mut manager);

        let summary = manager.get("ollama").unwrap();
        assert!(!summary.enabled);
        assert_eq!(manager.get_priority("ollama"), Some(99));
    }

    #[test]
    fn test_config_store_to_manager_roundtrip() {
        let mut store = ProviderConfigStore::new();
        store.register(light_config("a"));
        store.register(light_config("b"));

        let mut manager = ProviderManager::new();
        store.apply_to(&mut manager);

        let sorted = manager.list_enabled_sorted();
        assert_eq!(sorted.len(), 2);
    }
}
