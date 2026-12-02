use std::collections::BTreeMap;

use serde::Serialize;

use crate::platform::model::outlet::registry::{ModelProvider, ProviderRegistry};
use crate::platform::model::outlet::types::{
    CanonicalModelResponse, CapabilityRequirement, ModelOutletError, ModelRequest,
};
use crate::platform::model::providers::capabilities::ProviderCapabilities;
use crate::platform::model::providers::claude::ClaudeProvider;
use crate::platform::model::providers::config::{ProviderConfig, ProviderConfigStore};
use crate::platform::model::providers::health::ProviderHealth;
use crate::platform::model::providers::ollama::OllamaProvider;
use crate::platform::model::providers::openai::OpenAiProvider;

/// Summary of a provider for listing and inspection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProviderSummary {
    pub provider_id: String,
    pub enabled: bool,
    pub model_name: String,
    pub endpoint: String,
    pub capabilities: ProviderCapabilities,
    pub health: ProviderHealth,
}

/// Manages provider registration, configuration, capabilities, and health.
///
/// ## Contract
/// - Wraps ProviderRegistry for provider storage
/// - Tracks capabilities and health in parallel BTreeMaps
/// - Initialization is deterministic from a ProviderConfigStore
/// - No mutation of PlatformApi, CommandApi, or ExternalApi
#[derive(Debug)]
pub struct ProviderManager {
    registry: ProviderRegistry,
    capabilities: BTreeMap<String, ProviderCapabilities>,
    health: BTreeMap<String, ProviderHealth>,
    priorities: BTreeMap<String, u32>,
}

impl ProviderManager {
    pub fn new() -> Self {
        ProviderManager {
            registry: ProviderRegistry::new(),
            capabilities: BTreeMap::new(),
            health: BTreeMap::new(),
            priorities: BTreeMap::new(),
        }
    }

    /// Initialize the manager from a config store, registering all providers.
    pub fn initialize_from_config(&mut self, store: &ProviderConfigStore) {
        for config in store.providers.values() {
            self.register_from_config(config.clone());
        }
    }

    /// Register a single provider from its configuration.
    fn register_from_config(&mut self, config: ProviderConfig) {
        let id = config.provider_id.clone();
        let enabled = config.enabled;
        let priority = config.priority;

        let provider: Box<dyn ModelProvider> = match id.as_str() {
            "ollama" => Box::new(OllamaProvider::new(config)),
            "openai" => Box::new(OpenAiProvider::new(config)),
            "claude" => Box::new(ClaudeProvider::new(config)),
            _ => return,
        };

        let caps = Self::default_capabilities(&id);
        let health = ProviderHealth::unknown(enabled);

        self.capabilities.insert(id.clone(), caps);
        self.health.insert(id.clone(), health);
        self.priorities.insert(id.clone(), priority);
        self.registry.register(provider);
    }

    /// Register a provider with explicit capabilities, health, and priority.
    pub fn register_with_metadata(
        &mut self,
        provider: Box<dyn ModelProvider>,
        caps: ProviderCapabilities,
        health: ProviderHealth,
        priority: u32,
    ) {
        let id = provider.provider_id().to_string();
        self.capabilities.insert(id.clone(), caps);
        self.health.insert(id.clone(), health);
        self.priorities.insert(id.clone(), priority);
        self.registry.register(provider);
    }

    /// Get a provider by ID.
    pub fn get_provider(&self, id: &str) -> Option<&dyn ModelProvider> {
        self.registry.get(id)
    }

    /// Get capabilities for a provider.
    pub fn get_capabilities(&self, id: &str) -> Option<&ProviderCapabilities> {
        self.capabilities.get(id)
    }

    /// Get health for a provider.
    pub fn get_health(&self, id: &str) -> Option<&ProviderHealth> {
        self.health.get(id)
    }

    /// Check if a provider is enabled.
    pub fn is_enabled(&self, id: &str) -> bool {
        self.health.get(id).map(|h| h.enabled).unwrap_or(false)
    }

    /// List all registered provider IDs in deterministic order.
    pub fn list_providers(&self) -> Vec<&str> {
        self.registry.list()
    }

    /// List enabled provider IDs in deterministic order.
    pub fn list_enabled(&self) -> Vec<&str> {
        self.registry
            .list()
            .into_iter()
            .filter(|id| self.is_enabled(id))
            .collect()
    }

    /// Get detailed summaries for all providers.
    pub fn get_summaries(&self) -> Vec<ProviderSummary> {
        self.registry
            .list()
            .into_iter()
            .filter_map(|id| self.get_summary(id))
            .collect()
    }

    /// Get a detailed summary for a specific provider.
    pub fn get_summary(&self, id: &str) -> Option<ProviderSummary> {
        let provider = self.registry.get(id)?;
        let meta = provider.metadata();
        // We need the config to get model_name and endpoint — store them alongside
        // For now derive from the provider metadata and capability defaults
        Some(ProviderSummary {
            provider_id: id.to_string(),
            enabled: self.is_enabled(id),
            model_name: meta.provider_version.clone(),
            endpoint: String::new(),
            capabilities: self
                .get_capabilities(id)
                .cloned()
                .unwrap_or_default(),
            health: self.get_health(id).cloned().unwrap_or_else(|| ProviderHealth::unknown(false)),
        })
    }

    /// Get the priority of a provider (lower = higher priority).
    /// Returns u32::MAX if provider is not registered.
    pub fn get_priority(&self, id: &str) -> u32 {
        self.priorities.get(id).copied().unwrap_or(u32::MAX)
    }

    /// Check if a provider meets a capability requirement.
    pub fn meets_capability(&self, id: &str, requirement: &CapabilityRequirement) -> bool {
        self.capabilities.get(id).map_or(false, |caps| {
            (!requirement.requires_tool_calling || caps.tool_calling)
                && (!requirement.requires_structured_output || caps.structured_output)
                && (!requirement.requires_vision || caps.vision)
                && caps.max_context_window >= requirement.min_context_window
        })
    }

    /// List enabled providers sorted by priority (ascending), with ties
    /// broken by provider_id (alphabetical).
    pub fn list_enabled_sorted(&self) -> Vec<String> {
        let mut enabled: Vec<&str> = self.list_enabled();
        enabled.sort_by(|a, b| {
            let pa = self.get_priority(a);
            let pb = self.get_priority(b);
            pa.cmp(&pb).then(a.cmp(b))
        });
        enabled.into_iter().map(|s| s.to_string()).collect()
    }

    /// Number of registered providers.
    pub fn len(&self) -> usize {
        self.registry.len()
    }

    pub fn is_empty(&self) -> bool {
        self.registry.is_empty()
    }

    fn default_capabilities(id: &str) -> ProviderCapabilities {
        match id {
            "ollama" => ProviderCapabilities::ollama(),
            "openai" => ProviderCapabilities::openai_gpt4(),
            "claude" => ProviderCapabilities::claude_sonnet(),
            _ => ProviderCapabilities::basic(),
        }
    }
}

impl Default for ProviderManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        ProviderCapabilities::basic()
    }
}

// ── Delegation to ProviderRegistry ────────────────────────────────────

/// Delegate provider execution through the manager.
impl ProviderManager {
    /// Execute a model request through a specific provider.
    pub fn execute(
        &self,
        provider_id: &str,
        request: &ModelRequest,
    ) -> Result<CanonicalModelResponse, ModelOutletError> {
        match self.registry.get(provider_id) {
            Some(provider) => provider.execute(request),
            None => Err(ModelOutletError::NoProviderFound(provider_id.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make_config_store() -> ProviderConfigStore {
        let mut store = ProviderConfigStore::new();
        store.add(
            ProviderConfig::new("ollama", "http://localhost:11434/api/generate", "llama3.2")
                .with_priority(1),
        );
        store.add(
            ProviderConfig::new("openai", "https://api.openai.com/v1/chat/completions", "gpt-4")
                .with_priority(2)
                .with_api_key("sk-test"),
        );
        store.add(
            ProviderConfig::new("claude", "https://api.anthropic.com/v1/messages", "claude-sonnet-4-20250514")
                .with_priority(3)
                .with_api_key("sk-ant-test"),
        );
        store
    }

    #[test]
    fn test_provider_manager_empty() {
        let mgr = ProviderManager::new();
        assert!(mgr.is_empty());
        assert_eq!(mgr.len(), 0);
    }

    #[test]
    fn test_provider_manager_initialize_from_config() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        assert_eq!(mgr.len(), 3);
        assert!(mgr.get_provider("ollama").is_some());
        assert!(mgr.get_provider("openai").is_some());
        assert!(mgr.get_provider("claude").is_some());
    }

    #[test]
    fn test_provider_manager_capabilities() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);

        let ollama_caps = mgr.get_capabilities("ollama").unwrap();
        assert!(!ollama_caps.vision);
        assert!(ollama_caps.tool_calling);

        let openai_caps = mgr.get_capabilities("openai").unwrap();
        assert!(openai_caps.vision);
        assert!(openai_caps.structured_output);

        let claude_caps = mgr.get_capabilities("claude").unwrap();
        assert!(claude_caps.vision);
        assert_eq!(claude_caps.max_context_window, 200000);
    }

    #[test]
    fn test_provider_manager_health() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);

        for id in &["ollama", "openai", "claude"] {
            let health = mgr.get_health(id).unwrap();
            assert!(!health.reachable);
            assert!(health.enabled);
        }
    }

    #[test]
    fn test_provider_manager_is_enabled() {
        let mut mgr = ProviderManager::new();
        let disabled_cfg = ProviderConfig::new("ollama", "", "").disabled();
        let caps = ProviderCapabilities::ollama();
        let health = ProviderHealth::unknown(false);
        let provider: Box<dyn ModelProvider> = Box::new(OllamaProvider::new(disabled_cfg));
        mgr.register_with_metadata(provider, caps, health, 0);
        assert!(!mgr.is_enabled("ollama"));
    }

    #[test]
    fn test_provider_manager_list_enabled() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let enabled = mgr.list_enabled();
        assert_eq!(enabled.len(), 3);
        assert_eq!(enabled, vec!["claude", "ollama", "openai"]);
    }

    #[test]
    fn test_provider_manager_get_summaries() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let summaries = mgr.get_summaries();
        assert_eq!(summaries.len(), 3);

        for s in &summaries {
            assert!(!s.provider_id.is_empty());
            assert!(s.enabled);
            assert!(!s.capabilities.tool_calling || s.capabilities.max_context_window >= 4096);
        }
    }

    #[test]
    fn test_provider_manager_list_order_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference = mgr.list_providers();
        for _ in 0..100 {
            assert_eq!(mgr.list_providers(), reference);
        }
    }

    #[test]
    fn test_provider_manager_execute_unknown_provider() {
        let mgr = ProviderManager::new();
        let request = ModelRequest {
            intent: crate::platform::model::ModelIntent {
                query_type: crate::platform::model::QueryType::QuerySystem,
                entities: BTreeMap::new(),
                target_scope: crate::platform::model::TargetScope::System,
                confidence: 0.9,
            },
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        };
        let result = mgr.execute("nonexistent", &request);
        assert!(result.is_err());
        match result {
            Err(ModelOutletError::NoProviderFound(id)) => assert_eq!(id, "nonexistent"),
            _ => panic!("Expected NoProviderFound error"),
        }
    }

    #[test]
    fn test_provider_manager_register_unknown_skipped() {
        let mut store = ProviderConfigStore::new();
        store.add(ProviderConfig::new("unknown_vendor", "http://example.com", "model"));
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        assert!(mgr.is_empty());
    }

    #[test]
    fn test_provider_manager_get_summary_nonexistent() {
        let mgr = ProviderManager::new();
        assert!(mgr.get_summary("nonexistent").is_none());
    }

    #[test]
    fn test_provider_manager_capabilities_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference = mgr.get_capabilities("ollama").cloned();
        for _ in 0..100 {
            assert_eq!(mgr.get_capabilities("ollama").cloned(), reference);
        }
    }

    #[test]
    fn test_provider_manager_get_summaries_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference = mgr.get_summaries();
        for _ in 0..100 {
            assert_eq!(mgr.get_summaries(), reference);
        }
    }

    #[test]
    fn test_provider_manager_summary_serialization_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference = serde_json::to_string(&mgr.get_summaries()).unwrap();
        for _ in 0..100 {
            let json = serde_json::to_string(&mgr.get_summaries()).unwrap();
            assert_eq!(json, reference);
        }
    }

    #[test]
    fn test_provider_manager_list_enabled_sorted_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference = mgr.list_enabled_sorted();
        for _ in 0..100 {
            assert_eq!(mgr.list_enabled_sorted(), reference);
        }
    }

    #[test]
    fn test_provider_manager_priority_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference: Vec<(String, u32)> = mgr
            .list_providers()
            .iter()
            .map(|id| (id.to_string(), mgr.get_priority(id)))
            .collect();
        for _ in 0..100 {
            let current: Vec<(String, u32)> = mgr
                .list_providers()
                .iter()
                .map(|id| (id.to_string(), mgr.get_priority(id)))
                .collect();
            assert_eq!(current, reference);
        }
    }

    #[test]
    fn test_provider_manager_meets_capability_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let req = CapabilityRequirement {
            requires_tool_calling: true,
            requires_structured_output: false,
            requires_vision: false,
            min_context_window: 0,
        };
        let reference: Vec<(String, bool)> = mgr
            .list_providers()
            .iter()
            .map(|id| (id.to_string(), mgr.meets_capability(id, &req)))
            .collect();
        for _ in 0..100 {
            let current: Vec<(String, bool)> = mgr
                .list_providers()
                .iter()
                .map(|id| (id.to_string(), mgr.meets_capability(id, &req)))
                .collect();
            assert_eq!(current, reference);
        }
    }

    #[test]
    fn test_provider_manager_is_enabled_deterministic() {
        let store = make_config_store();
        let mut mgr = ProviderManager::new();
        mgr.initialize_from_config(&store);
        let reference: Vec<(String, bool)> = mgr
            .list_providers()
            .iter()
            .map(|id| (id.to_string(), mgr.is_enabled(id)))
            .collect();
        for _ in 0..100 {
            let current: Vec<(String, bool)> = mgr
                .list_providers()
                .iter()
                .map(|id| (id.to_string(), mgr.is_enabled(id)))
                .collect();
            assert_eq!(current, reference);
        }
    }
}
