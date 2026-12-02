// Strata Platform — ProviderRegistry
//
// Central registry of all available model providers.
// Providers are stored in a BTreeMap for deterministic ordering.
// All operations are O(log n) and fully deterministic.

use std::collections::BTreeMap;
use std::fmt::Debug;

use super::types::{CanonicalModelResponse, ModelOutletError, ModelRequest, ModelMetadata};

/// A model provider capable of executing a model request.
///
/// ## Contract
/// - Providers MUST be deterministic for identical inputs
/// - Providers MUST NOT mutate any shared state
/// - Providers MUST return outputs that can be normalized to CanonicalModelResponse
/// - The provider_id MUST be unique and stable across calls
pub trait ModelProvider: Debug + Send + Sync {
    /// Unique stable identifier for this provider.
    fn provider_id(&self) -> &str;

    /// Execute a model request and return the provider output.
    ///
    /// The output is a raw provider-specific string that will be normalized
    /// into a CanonicalModelResponse by the normalize module.
    fn execute(&self, request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError>;

    /// Metadata about this provider and its underlying model.
    fn metadata(&self) -> ModelMetadata;
}

/// Central registry of model providers with deterministic ordering.
///
/// ## Contract
/// - Providers are stored in BTreeMap for stable iteration order
/// - Registration order does not affect retrieval
/// - No two providers may share the same provider_id
#[derive(Debug)]
pub struct ProviderRegistry {
    providers: BTreeMap<String, Box<dyn ModelProvider>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        ProviderRegistry {
            providers: BTreeMap::new(),
        }
    }

    /// Register a provider. Panics if a provider with the same ID already exists.
    pub fn register(&mut self, provider: Box<dyn ModelProvider>) {
        let id = provider.provider_id().to_string();
        if self.providers.contains_key(&id) {
            panic!("Provider '{}' is already registered", id);
        }
        self.providers.insert(id, provider);
    }

    /// Get a provider by ID.
    pub fn get(&self, id: &str) -> Option<&dyn ModelProvider> {
        self.providers.get(id).map(|p| p.as_ref())
    }

    /// List all registered provider IDs in deterministic order.
    pub fn list(&self) -> Vec<&str> {
        self.providers.keys().map(|k| k.as_str()).collect()
    }

    /// Returns the number of registered providers.
    pub fn len(&self) -> usize {
        self.providers.len()
    }

    /// Returns true if no providers are registered.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test provider used for registry tests.
    #[derive(Debug)]
    struct TestProvider {
        id: String,
        ver: String,
    }

    impl TestProvider {
        fn new(id: &str, ver: &str) -> Self {
            TestProvider { id: id.to_string(), ver: ver.to_string() }
        }
    }

    impl ModelProvider for TestProvider {
        fn provider_id(&self) -> &str {
            &self.id
        }

        fn execute(&self, _request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError> {
            Ok(CanonicalModelResponse {
                response_text: format!("response from {}", self.id),
                confidence: 0.8,
                referenced_snapshots: vec![],
                provider_id: self.id.clone(),
                model_metadata: ModelMetadata {
                    provider_version: self.ver.clone(),
                    latency_ms: None,
                },
                structured: None,
            })
        }

        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                provider_version: self.ver.clone(),
                latency_ms: None,
            }
        }
    }

    #[test]
    fn test_registry_empty() {
        let reg = ProviderRegistry::new();
        assert!(reg.is_empty());
        assert_eq!(reg.len(), 0);
        assert!(reg.list().is_empty());
    }

    #[test]
    fn test_registry_register_and_get() {
        let mut reg = ProviderRegistry::new();
        reg.register(Box::new(TestProvider::new("p1", "1.0")));
        assert_eq!(reg.len(), 1);
        let p = reg.get("p1").unwrap();
        assert_eq!(p.provider_id(), "p1");
    }

    #[test]
    fn test_registry_list_order() {
        let mut reg = ProviderRegistry::new();
        reg.register(Box::new(TestProvider::new("z_provider", "1.0")));
        reg.register(Box::new(TestProvider::new("a_provider", "2.0")));
        let list = reg.list();
        assert_eq!(list, vec!["a_provider", "z_provider"]);
    }

    #[test]
    fn test_registry_get_nonexistent() {
        let reg = ProviderRegistry::new();
        assert!(reg.get("nonexistent").is_none());
    }

    #[test]
    #[should_panic(expected = "already registered")]
    fn test_registry_duplicate_panics() {
        let mut reg = ProviderRegistry::new();
        reg.register(Box::new(TestProvider::new("dup", "1.0")));
        reg.register(Box::new(TestProvider::new("dup", "1.0")));
    }

    #[test]
    fn test_registry_100_run_determinism() {
        for _ in 0..100 {
            let mut reg = ProviderRegistry::new();
            reg.register(Box::new(TestProvider::new("b", "1.0")));
            reg.register(Box::new(TestProvider::new("a", "2.0")));
            reg.register(Box::new(TestProvider::new("c", "3.0")));
            assert_eq!(reg.list(), vec!["a", "b", "c"]);
        }
    }
}
