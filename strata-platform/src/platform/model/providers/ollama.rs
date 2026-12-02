use crate::platform::model::outlet::registry::ModelProvider;
use crate::platform::model::outlet::types::{
    CanonicalModelResponse, ModelMetadata, ModelOutletError, ModelRequest,
};
use crate::platform::model::providers::config::ProviderConfig;
use crate::platform::model::providers::health::ProviderHealth;

/// Ollama model provider — connects to local Ollama instances.
///
/// ## Contract
/// - No access to PlatformApi, CommandApi, or ExternalApi
/// - Text generation only — no tool execution
/// - Builds request, sends via HTTP, normalizes response
#[derive(Debug)]
pub struct OllamaProvider {
    config: ProviderConfig,
}

impl OllamaProvider {
    pub fn new(config: ProviderConfig) -> Self {
        OllamaProvider { config }
    }

    /// Build the Ollama API request body from a prompt string.
    pub fn build_request_body(&self, prompt: &str) -> serde_json::Value {
        serde_json::json!({
            "model": self.config.model_name,
            "prompt": prompt,
            "stream": false,
        })
    }

    /// Parse the Ollama /api/generate response into response text.
    pub fn parse_response(&self, body: serde_json::Value) -> Result<String, ModelOutletError> {
        body.get("response")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| {
                ModelOutletError::NormalizationFailed(
                    "Ollama response missing 'response' field".to_string(),
                )
            })
    }

    /// Format a prompt string from the model request.
    fn format_prompt(&self, request: &ModelRequest) -> String {
        let mut parts: Vec<String> = Vec::new();

        parts.push(format!(
            "Query: {:?}\nConfidence: {}",
            request.intent.query_type, request.intent.confidence
        ));

        for snap in &request.snapshots {
            let snap_text = serde_json::to_string(snap).unwrap_or_default();
            parts.push(format!("Context: {}", snap_text));
        }

        parts.push("Please provide a response based on the above context.".to_string());
        parts.join("\n\n")
    }

    fn send_request(&self, body: serde_json::Value) -> Result<serde_json::Value, ModelOutletError> {
        let response = ureq::post(&self.config.endpoint)
            .send_json(&body)
            .map_err(|e| {
                ModelOutletError::ProviderExecutionFailed(format!(
                    "Ollama HTTP error: {}",
                    e
                ))
            })?;

        let bytes = response.into_body().read_to_vec().map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "Ollama response read error: {}",
                e
            ))
        })?;

        serde_json::from_slice(&bytes).map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "Ollama response parse error: {}",
                e
            ))
        })
    }
}

impl ModelProvider for OllamaProvider {
    fn provider_id(&self) -> &str {
        &self.config.provider_id
    }

    fn execute(&self, request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError> {
        let prompt = self.format_prompt(request);
        let body = self.build_request_body(&prompt);
        let response_body = self.send_request(body)?;
        let text = self.parse_response(response_body)?;

        Ok(CanonicalModelResponse {
            response_text: text,
            confidence: request.intent.confidence,
            referenced_snapshots: request.snapshots.clone(),
            provider_id: self.config.provider_id.clone(),
            model_metadata: ModelMetadata {
                provider_version: "0.1".to_string(),
                latency_ms: None,
            },
            structured: None,
        })
    }

    fn metadata(&self) -> ModelMetadata {
        ModelMetadata {
            provider_version: "0.1".to_string(),
            latency_ms: None,
        }
    }
}

impl From<&OllamaProvider> for ProviderHealth {
    fn from(provider: &OllamaProvider) -> Self {
        ProviderHealth::unknown(provider.config.enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::{ModelIntent, QueryType, TargetScope};
    use std::collections::BTreeMap;

    fn make_request() -> ModelRequest {
        ModelRequest {
            intent: ModelIntent {
                query_type: QueryType::QuerySystem,
                entities: BTreeMap::new(),
                target_scope: TargetScope::System,
                confidence: 0.9,
            },
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        }
    }

    #[test]
    fn test_ollama_build_request_body() {
        let cfg = ProviderConfig::new("ollama", "http://localhost:11434/api/generate", "llama3.2");
        let provider = OllamaProvider::new(cfg);
        let body = provider.build_request_body("test prompt");
        assert_eq!(body["model"], "llama3.2");
        assert_eq!(body["prompt"], "test prompt");
        assert_eq!(body["stream"], false);
    }

    #[test]
    fn test_ollama_parse_response_valid() {
        let cfg = ProviderConfig::new("ollama", "", "");
        let provider = OllamaProvider::new(cfg);
        let body = serde_json::json!({"response": "Hello, world!"});
        let result = provider.parse_response(body).unwrap();
        assert_eq!(result, "Hello, world!");
    }

    #[test]
    fn test_ollama_parse_response_missing_field() {
        let cfg = ProviderConfig::new("ollama", "", "");
        let provider = OllamaProvider::new(cfg);
        let body = serde_json::json!({"other": "data"});
        let result = provider.parse_response(body);
        assert!(result.is_err());
    }

    #[test]
    fn test_ollama_format_prompt() {
        let cfg = ProviderConfig::new("ollama", "", "");
        let provider = OllamaProvider::new(cfg);
        let prompt = provider.format_prompt(&make_request());
        assert!(prompt.contains("QuerySystem"));
        assert!(prompt.contains("0.9"));
    }

    #[test]
    fn test_ollama_provider_id() {
        let cfg = ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2");
        let provider = OllamaProvider::new(cfg);
        assert_eq!(provider.provider_id(), "ollama");
    }

    #[test]
    fn test_ollama_build_request_deterministic() {
        let cfg = ProviderConfig::new("ollama", "http://localhost:11434", "llama3.2");
        let provider = OllamaProvider::new(cfg);
        let body1 = provider.build_request_body("same prompt");
        let body2 = provider.build_request_body("same prompt");
        assert_eq!(
            serde_json::to_string(&body1).unwrap(),
            serde_json::to_string(&body2).unwrap()
        );
    }

    #[test]
    fn test_ollama_parse_response_100_run_determinism() {
        let cfg = ProviderConfig::new("ollama", "", "");
        let provider = OllamaProvider::new(cfg);
        let body = serde_json::json!({"response": "deterministic"});
        for _ in 0..100 {
            assert_eq!(provider.parse_response(body.clone()).unwrap(), "deterministic");
        }
    }
}
