use crate::platform::model::outlet::registry::ModelProvider;
use crate::platform::model::outlet::types::{
    CanonicalModelResponse, ModelMetadata, ModelOutletError, ModelRequest,
};
use crate::platform::model::providers::config::ProviderConfig;
use crate::platform::model::providers::health::ProviderHealth;

/// Anthropic Claude model provider — connects to the Anthropic API.
///
/// ## Contract
/// - No access to PlatformApi, CommandApi, or ExternalApi
/// - Text generation only — no tool execution
/// - Builds request, sends via HTTP, normalizes response
#[derive(Debug)]
pub struct ClaudeProvider {
    config: ProviderConfig,
}

impl ClaudeProvider {
    pub fn new(config: ProviderConfig) -> Self {
        ClaudeProvider { config }
    }

    /// Build the Anthropic messages API request body.
    pub fn build_request_body(&self, messages: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({
            "model": self.config.model_name,
            "max_tokens": 2048,
            "messages": messages,
        })
    }

    /// Build a messages array from the model request.
    pub fn build_messages(&self, request: &ModelRequest) -> Vec<serde_json::Value> {
        let mut messages: Vec<serde_json::Value> = Vec::new();

        let context_parts: Vec<String> = request
            .snapshots
            .iter()
            .map(|s| serde_json::to_string(s).unwrap_or_default())
            .collect();

        let content = if context_parts.is_empty() {
            format!(
                "Query: {:?}\nConfidence: {}\nTarget: {:?}",
                request.intent.query_type,
                request.intent.confidence,
                request.intent.target_scope
            )
        } else {
            format!(
                "System context:\n{}\n\nQuery: {:?}\nConfidence: {}\nTarget: {:?}",
                context_parts.join("\n"),
                request.intent.query_type,
                request.intent.confidence,
                request.intent.target_scope
            )
        };

        messages.push(serde_json::json!({
            "role": "user",
            "content": content
        }));

        messages
    }

    /// Parse the Anthropic messages API response into response text.
    pub fn parse_response(&self, body: serde_json::Value) -> Result<String, ModelOutletError> {
        let content = body.get("content").and_then(|c| c.as_array()).ok_or_else(
            || {
                ModelOutletError::NormalizationFailed(
                    "Claude response missing 'content' array".to_string(),
                )
            },
        )?;

        let texts: Vec<String> = content
            .iter()
            .filter_map(|block| {
                if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                    block.get("text").and_then(|t| t.as_str()).map(|s| s.to_string())
                } else {
                    None
                }
            })
            .collect();

        if texts.is_empty() {
            return Err(ModelOutletError::NormalizationFailed(
                "Claude response has no text content blocks".to_string(),
            ));
        }

        Ok(texts.join("\n"))
    }

    fn send_request(&self, body: serde_json::Value) -> Result<serde_json::Value, ModelOutletError> {
        let mut builder = ureq::post(&self.config.endpoint)
            .header("Content-Type", "application/json");

        if let Some(ref key) = self.config.api_key {
            builder = builder.header("x-api-key", key);
            builder = builder.header("anthropic-version", "2023-06-01");
        }

        let response = builder.send_json(&body).map_err(|e| {
            ModelOutletError::ProviderExecutionFailed(format!(
                "Claude HTTP error: {}",
                e
            ))
        })?;

        let bytes = response.into_body().read_to_vec().map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "Claude response read error: {}",
                e
            ))
        })?;

        serde_json::from_slice(&bytes).map_err(|e| {
            ModelOutletError::NormalizationFailed(format!(
                "Claude response parse error: {}",
                e
            ))
        })
    }
}

impl ModelProvider for ClaudeProvider {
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

impl From<&ClaudeProvider> for ProviderHealth {
    fn from(provider: &ClaudeProvider) -> Self {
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
    fn test_claude_build_messages() {
        let cfg = ProviderConfig::new("claude", "https://api.anthropic.com/v1/messages", "claude-sonnet-4-20250514");
        let provider = ClaudeProvider::new(cfg);
        let req = make_request();
        let msgs = provider.build_messages(&req);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0]["role"], "user");
        assert!(msgs[0]["content"].as_str().unwrap().contains("QuerySystem"));
    }

    #[test]
    fn test_claude_build_request_body() {
        let cfg = ProviderConfig::new("claude", "https://api.anthropic.com/v1/messages", "claude-sonnet-4-20250514");
        let provider = ClaudeProvider::new(cfg);
        let msgs = vec![serde_json::json!({"role": "user", "content": "hello"})];
        let body = provider.build_request_body(msgs);
        assert_eq!(body["model"], "claude-sonnet-4-20250514");
        assert_eq!(body["messages"][0]["content"], "hello");
    }

    #[test]
    fn test_claude_parse_response_valid() {
        let cfg = ProviderConfig::new("claude", "", "");
        let provider = ClaudeProvider::new(cfg);
        let body = serde_json::json!({
            "content": [
                {"type": "text", "text": "Hello from Claude"}
            ]
        });
        let result = provider.parse_response(body).unwrap();
        assert_eq!(result, "Hello from Claude");
    }

    #[test]
    fn test_claude_parse_response_multiple_blocks() {
        let cfg = ProviderConfig::new("claude", "", "");
        let provider = ClaudeProvider::new(cfg);
        let body = serde_json::json!({
            "content": [
                {"type": "text", "text": "First block"},
                {"type": "text", "text": "Second block"}
            ]
        });
        let result = provider.parse_response(body).unwrap();
        assert_eq!(result, "First block\nSecond block");
    }

    #[test]
    fn test_claude_parse_response_no_text_blocks() {
        let cfg = ProviderConfig::new("claude", "", "");
        let provider = ClaudeProvider::new(cfg);
        let body = serde_json::json!({
            "content": [
                {"type": "tool_use", "text": "irrelevant"}
            ]
        });
        let result = provider.parse_response(body);
        assert!(result.is_err());
    }

    #[test]
    fn test_claude_parse_response_missing_content() {
        let cfg = ProviderConfig::new("claude", "", "");
        let provider = ClaudeProvider::new(cfg);
        let body = serde_json::json!({"other": "data"});
        let result = provider.parse_response(body);
        assert!(result.is_err());
    }

    #[test]
    fn test_claude_provider_id() {
        let cfg = ProviderConfig::new("claude", "", "claude-sonnet-4-20250514");
        let provider = ClaudeProvider::new(cfg);
        assert_eq!(provider.provider_id(), "claude");
    }

    #[test]
    fn test_claude_build_messages_with_snapshots() {
        use crate::platform::model::ReferencedSnapshot;
        use crate::platform::observability::types::SystemSnapshot;

        let cfg = ProviderConfig::new("claude", "", "claude-sonnet-4-20250514");
        let provider = ClaudeProvider::new(cfg);
        let mut req = make_request();
        req.snapshots = vec![ReferencedSnapshot::System(SystemSnapshot {
            schema_version: 1,
            generated_at_sequence: 0,
            active_session: None,
            session_count: 0,
            trace_count: 0,
            memory_summary: crate::platform::observability::types::MemorySummary {
                update_counter: 0,
                last_updated_trace_id: String::new(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: crate::platform::observability::types::GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            last_execution: None,
        })];

        let msgs = provider.build_messages(&req);
        assert_eq!(msgs.len(), 1);
        let content = msgs[0]["content"].as_str().unwrap();
        assert!(content.contains("System context"));
        assert!(content.contains("schema_version"));
    }

    #[test]
    fn test_claude_parse_response_100_run_determinism() {
        let cfg = ProviderConfig::new("claude", "", "");
        let provider = ClaudeProvider::new(cfg);
        let body = serde_json::json!({
            "content": [{"type": "text", "text": "deterministic"}]
        });
        for _ in 0..100 {
            assert_eq!(provider.parse_response(body.clone()).unwrap(), "deterministic");
        }
    }
}
