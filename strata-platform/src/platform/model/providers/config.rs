use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Pure configuration for a model provider.
///
/// No runtime state, no health data, no capability inference.
/// Fully serializable for filesystem persistence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub provider_id: String,
    pub endpoint: String,
    pub model_name: String,
    pub enabled: bool,
    pub priority: u32,
    pub api_key: Option<String>,
    pub organization: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

impl ProviderConfig {
    pub fn new(provider_id: &str, endpoint: &str, model_name: &str) -> Self {
        ProviderConfig {
            provider_id: provider_id.to_string(),
            endpoint: endpoint.to_string(),
            model_name: model_name.to_string(),
            enabled: true,
            priority: 0,
            api_key: None,
            organization: None,
            metadata: BTreeMap::new(),
        }
    }

    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_api_key(mut self, key: &str) -> Self {
        self.api_key = Some(key.to_string());
        self
    }

    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

/// File-backed store for provider configurations.
///
/// Deterministic load/save via serde_json. No dynamic reload, no watchers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfigStore {
    pub providers: BTreeMap<String, ProviderConfig>,
}

impl ProviderConfigStore {
    pub fn new() -> Self {
        ProviderConfigStore {
            providers: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, config: ProviderConfig) {
        self.providers.insert(config.provider_id.clone(), config);
    }

    pub fn get(&self, id: &str) -> Option<&ProviderConfig> {
        self.providers.get(id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.providers.remove(id).is_some()
    }

    pub fn list(&self) -> Vec<&str> {
        self.providers.keys().map(|k| k.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.providers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }

    pub fn save_to_file(&self, path: &str) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Serialization failed: {}", e))?;
        std::fs::write(path, &json)
            .map_err(|e| format!("Write failed: {}", e))
    }

    pub fn load_from_file(path: &str) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Read failed: {}", e))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Deserialization failed: {}", e))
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

    #[test]
    fn test_config_new() {
        let cfg = ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2");
        assert_eq!(cfg.provider_id, "ollama");
        assert_eq!(cfg.endpoint, "http://localhost:11434");
        assert!(cfg.enabled);
        assert!(cfg.api_key.is_none());
    }

    #[test]
    fn test_config_with_priority() {
        let cfg = ProviderConfig::new("p1", "", "").with_priority(10);
        assert_eq!(cfg.priority, 10);
    }

    #[test]
    fn test_config_disabled() {
        let cfg = ProviderConfig::new("p1", "", "").disabled();
        assert!(!cfg.enabled);
    }

    #[test]
    fn test_config_serialization_deterministic() {
        let cfg = ProviderConfig {
            provider_id: "test".to_string(),
            endpoint: "http://endpoint".to_string(),
            model_name: "model".to_string(),
            enabled: true,
            priority: 5,
            api_key: None,
            organization: None,
            metadata: BTreeMap::from([("key".to_string(), "value".to_string())]),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&cfg).unwrap(), json);
        }
    }

    #[test]
    fn test_config_deserialize() {
        let json = r#"{
            "provider_id": "test",
            "endpoint": "http://endpoint",
            "model_name": "model",
            "enabled": true,
            "priority": 0,
            "api_key": null,
            "organization": null,
            "metadata": {}
        }"#;
        let cfg: ProviderConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.provider_id, "test");
        assert_eq!(cfg.model_name, "model");
    }

    #[test]
    fn test_store_new_empty() {
        let store = ProviderConfigStore::new();
        assert!(store.is_empty());
    }

    #[test]
    fn test_store_add_get() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("p1", "http://e1", "m1"));
        assert_eq!(store.len(), 1);
        assert!(store.get("p1").is_some());
        assert!(store.get("nonexistent").is_none());
    }

    #[test]
    fn test_store_remove() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("p1", "", ""));
        assert!(store.remove("p1"));
        assert!(!store.remove("p1"));
    }

    #[test]
    fn test_store_list_ordering() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("z_provider", "", ""));
        store.add(ProviderConfig::new("a_provider", "", ""));
        let list = store.list();
        assert_eq!(list, vec!["a_provider", "z_provider"]);
    }

    #[test]
    fn test_store_save_load_roundtrip() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2"));
        store.add(ProviderConfig::new("openai", "https://api.openai.com", "gpt-4"));

        let path = "/tmp/test_providers.json";
        store.save_to_file(path).unwrap();
        let loaded = ProviderConfigStore::load_from_file(path).unwrap();
        assert_eq!(loaded.len(), 2);
        assert!(loaded.get("ollama").is_some());
        assert!(loaded.get("openai").is_some());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn test_store_save_load_100_run_determinism() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("a", "http://a", "ma").with_priority(1));
        store.add(ProviderConfig::new("b", "http://b", "mb").with_priority(2));
        let path = "/tmp/test_providers_det.json";
        let reference = {
            store.save_to_file(path).unwrap();
            std::fs::read_to_string(path).unwrap()
        };
        for _ in 0..100 {
            store.save_to_file(path).unwrap();
            let current = std::fs::read_to_string(path).unwrap();
            assert_eq!(current, reference);
        }
        std::fs::remove_file(path).ok();
    }
}
