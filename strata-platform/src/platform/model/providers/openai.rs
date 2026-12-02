use crate::platform::model::outlet::registry::ModelProvider;
use crate::platform::model::outlet::types::{
    CanonicalModelResponse, ModelMetadata, ModelOutletError, ModelRequest,
};
use crate::platform::model::providers::config::ProviderConfig;
use crate::platform::model::providers::health::ProviderHealth;

/// OpenAI model provider — connects to the OpenAI API.
///
/// ## Contract
/// - No access to PlatformApi, CommandApi, or ExternalApi
/// - Text generation only — no tool execution
/// - Builds request, sends via HTTP, normalizes response
#[derive(Debug)]
pub struct OpenAiProvider {
    config: ProviderConfig,
}

impl OpenAiProvider {
    pub fn new(config: ProviderConfig) -> Self {
        OpenAiProvider { config }
    }

    /// Build the OpenAI chat completions request body.
    pub fn build_request_body(&self, messages: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({
            "model": self.config.model_name,
            "messages": messages,
            "max_tokens": 2048,
        })
    }

    /// Build a chat messages array from the model request.
    pub fn build_messages(&self, request: &ModelRequest) -> Vec<serde_json::Value> {
        let mut messages: Vec<serde_json::Value> = Vec::new();

        let system_parts: Vec<String> = request
            .snapshots
            .iter()
            .map(|s| serde_json::to_string(s).unwrap_or_default())
            .collect();
        if !system_parts.is_empty() {
            messages.push(serde_json::json!({
                "role": "system",
                "content": format!("System context:\n{}", system_parts.join("\n"))
            }));
        }

        let user_content = format!(
            "Query: {:?}\nConfidence: {}\nTarget: {:?}",
            request.intent.query_type,
            request.intent.confidence,
            request.intent.target_scope
        );
        messages.push(serde_json::json!({
            "role": "user",
            "content": user_content
        }));

        messages
    }

    /// Parse the OpenAI chat completions response into response text.
    pub fn parse_response(&self, body: serde_json::Value) -> Result<String, ModelOutletError> {
        let choice = body
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .ok_or_else(|| {
                ModelOutletError::NormalizationFailed(
                    "OpenAI response missing 'choices' array".to_string(),
                )
            })?;

        choice
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| {
                ModelOutletError::NormalizationFailed(
                    "OpenAI response missing message.content".to_string(),
                )
            })
    }

    fn send_request(&self, body: serde_json::Value) -> Result<serde_json::Value, ModelOutletError> {
        let mut builder = ureq::post(&self.config.endpoint)
            .header("Content-Type", "application/json");

        if let Some(ref key) = self.config.api_key {
            builder = builder.header("Authorization", &format!("Bearer {}", key));
        }

        let response = builder.send_json(&body).map_err(|e| {
            ModelOutletError::ProviderExecutionFailed(format!(
                "OpenAI HTTP error: {}",
                e
            ))
        })?;

        let bytes = response.into_body().read_to_vec().map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "OpenAI response read error: {}",
                e
            ))
        })?;

        serde_json::from_slice(&bytes).map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "OpenAI response parse error: {}",
                e
            ))
        })
    }
}

impl ModelProvider for OpenAiProvider {
    fn provider_id(&self) -> &str {
        &self.config.provider_id
    }

    fn execute(&self, request: &ModelRequest) -> Result<CanonicalModelResponse, ModelOutletError> {
        let messages = self.build_messages(request);
        let body = self.build_request_body(messages);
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

impl From<&OpenAiProvider> for ProviderHealth {
    fn from(provider: &OpenAiProvider) -> Self {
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
    fn test_openai_build_messages() {
        let cfg = ProviderConfig::new("openai", "https://api.openai.com/v1/chat/completions", "gpt-4");
        let provider = OpenAiProvider::new(cfg);
        let req = make_request();
        let msgs = provider.build_messages(&req);
        assert_eq!(msgs.len(), 1); // no snapshots → no system message
        assert_eq!(msgs[0]["role"], "user");
    }

    #[test]
    fn test_openai_build_request_body() {
        let cfg = ProviderConfig::new("openai", "https://api.openai.com/v1/chat/completions", "gpt-4");
        let provider = OpenAiProvider::new(cfg);
        let msgs = vec![serde_json::json!({"role": "user", "content": "hello"})];
        let body = provider.build_request_body(msgs);
        assert_eq!(body["model"], "gpt-4");
        assert_eq!(body["messages"][0]["content"], "hello");
    }

    #[test]
    fn test_openai_parse_response_valid() {
        let cfg = ProviderConfig::new("openai", "", "");
        let provider = OpenAiProvider::new(cfg);
        let body = serde_json::json!({
            "choices": [{
                "message": {"content": "Hello from OpenAI"}
            }]
        });
        let result = provider.parse_response(body).unwrap();
        assert_eq!(result, "Hello from OpenAI");
    }

    #[test]
    fn test_openai_parse_response_missing_choices() {
        let cfg = ProviderConfig::new("openai", "", "");
        let provider = OpenAiProvider::new(cfg);
        let body = serde_json::json!({"other": "data"});
        let result = provider.parse_response(body);
        assert!(result.is_err());
    }

    #[test]
    fn test_openai_parse_response_missing_content() {
        let cfg = ProviderConfig::new("openai", "", "");
        let provider = OpenAiProvider::new(cfg);
        let body = serde_json::json!({
            "choices": [{"message": {}}]
        });
        let result = provider.parse_response(body);
        assert!(result.is_err());
    }

    #[test]
    fn test_openai_provider_id() {
        let cfg = ProviderConfig::new("openai", "", "gpt-4");
        let provider = OpenAiProvider::new(cfg);
        assert_eq!(provider.provider_id(), "openai");
    }

    #[test]
    fn test_openai_parse_response_100_run_determinism() {
        let cfg = ProviderConfig::new("openai", "", "");
        let provider = OpenAiProvider::new(cfg);
        let body = serde_json::json!({
            "choices": [{"message": {"content": "deterministic"}}]
        });
        for _ in 0..100 {
            assert_eq!(provider.parse_response(body.clone()).unwrap(), "deterministic");
        }
    }
}
