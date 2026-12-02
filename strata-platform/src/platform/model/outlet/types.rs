// Strata Platform — ModelOutlet Types
//
// Core types for the model execution boundary layer.
// ModelRequest is the ONLY input type. CanonicalModelResponse is the ONLY output type.

use serde::{Deserialize, Serialize};

use crate::platform::model::{ModelIntent, ReferencedSnapshot};

/// Version of the ModelOutlet contract.
/// Increment when making breaking changes to ModelRequest or CanonicalModelResponse.
pub const OUTLET_VERSION: u64 = 1;

/// The ONLY input type accepted by ModelOutlet.
///
/// Bundles the parsed intent with the snapshots needed to fulfill it,
/// plus optional session metadata and execution context for provider routing.
#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub intent: ModelIntent,
    pub snapshots: Vec<ReferencedSnapshot>,
    pub session_metadata: Option<SessionMetadata>,
    pub execution_context: Option<ExecutionContext>,
}

/// Optional metadata about the current session context.
#[derive(Debug, Clone, Serialize)]
pub struct SessionMetadata {
    pub session_id: Option<String>,
    pub preferred_provider: Option<String>,
    pub trace_count: u64,
    pub command_count: u64,
}

/// Optional execution context for provider-aware routing.
#[derive(Debug, Clone, Serialize)]
pub struct ExecutionContext {
    pub retry_count: u32,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f64>,
    /// Optional capability requirements for provider selection.
    /// When present, the router will only select providers meeting
    /// all specified requirements.
    pub capability_requirement: Option<CapabilityRequirement>,
}

/// Capability requirements for deterministic provider selection.
///
/// When present on a request, the router will only select providers
/// that meet all specified requirements.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CapabilityRequirement {
    pub requires_tool_calling: bool,
    pub requires_structured_output: bool,
    pub requires_vision: bool,
    pub min_context_window: u64,
}

impl CapabilityRequirement {
    pub fn none() -> Self {
        CapabilityRequirement {
            requires_tool_calling: false,
            requires_structured_output: false,
            requires_vision: false,
            min_context_window: 0,
        }
    }
}

/// Structured output variants that ModelOutlet may return alongside text.
///
/// ToolCall is never executed inside the platform layer — it is passed
/// through unchanged for the consumer (UI/Service/Agent) to handle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ModelStructuredOutput {
    Text(String),
    ToolCall { tool_id: String, arguments: serde_json::Value },
}

/// Canonical output from ModelOutlet.
///
/// Normalized format that all providers must conform to.
/// This is the ONLY output type from ModelOutlet. Consumers (UI, Service)
/// MUST NOT access provider-specific output formats.
///
/// The `structured` field is optional and backward compatible — existing
/// consumers that don't check it will continue to work unchanged.
#[derive(Debug, Clone, Serialize)]
pub struct CanonicalModelResponse {
    pub response_text: String,
    pub confidence: f64,
    pub referenced_snapshots: Vec<ReferencedSnapshot>,
    pub provider_id: String,
    pub model_metadata: ModelMetadata,
    /// Optional structured output (e.g. ToolCall). Backward compatible
    /// — None means no structured output was requested or produced.
    pub structured: Option<ModelStructuredOutput>,
}

/// Metadata about the provider and model that generated the response.
#[derive(Debug, Clone, Serialize)]
pub struct ModelMetadata {
    pub provider_version: String,
    pub latency_ms: Option<u64>,
}

/// Errors from the ModelOutlet layer.
#[derive(Debug, Clone)]
pub enum ModelOutletError {
    NoProviderFound(String),
    ProviderExecutionFailed(String),
    NormalizationFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::{ModelIntent, QueryType, TargetScope};
    use std::collections::BTreeMap;

    #[test]
    fn test_outlet_version_is_frozen_at_1() {
        assert_eq!(OUTLET_VERSION, 1, "OUTLET_VERSION has changed — this requires a documented version bump strategy");
    }

    #[test]
    fn test_model_request_schema_frozen() {
        let intent = ModelIntent {
            query_type: QueryType::QuerySystem,
            entities: BTreeMap::new(),
            target_scope: TargetScope::System,
            confidence: 0.8,
        };
        let request = ModelRequest {
            intent,
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        };
        // Verify all fields are accessible
        let _ = request.intent;
        let _ = request.snapshots;
        let _ = request.session_metadata;
        let _ = request.execution_context;
    }

    #[test]
    fn test_canonical_response_schema_frozen() {
        let meta = ModelMetadata {
            provider_version: "1.0".to_string(),
            latency_ms: None,
        };
        let response = CanonicalModelResponse {
            response_text: "test".to_string(),
            confidence: 0.8,
            referenced_snapshots: vec![],
            provider_id: "test_provider".to_string(),
            model_metadata: meta,
            structured: None,
        };
        // Verify all fields are accessible
        let _ = response.response_text;
        let _ = response.confidence;
        let _ = response.referenced_snapshots;
        let _ = response.provider_id;
        let _ = response.model_metadata;
        let _ = response.structured;
    }

    #[test]
    fn test_canonical_response_serialization_deterministic() {
        let meta = ModelMetadata {
            provider_version: "2.0".to_string(),
            latency_ms: Some(100),
        };
        let response = CanonicalModelResponse {
            response_text: "deterministic".to_string(),
            confidence: 0.95,
            referenced_snapshots: vec![],
            provider_id: "p1".to_string(),
            model_metadata: meta,
            structured: None,
        };
        let json = serde_json::to_string(&response).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&response).unwrap(), json);
        }
    }

    #[test]
    fn test_session_metadata_schema_frozen() {
        let meta = SessionMetadata {
            session_id: Some("s1".to_string()),
            preferred_provider: None,
            trace_count: 10,
            command_count: 5,
        };
        let _ = meta.session_id;
        let _ = meta.preferred_provider;
        let _ = meta.trace_count;
        let _ = meta.command_count;
    }

    #[test]
    fn test_execution_context_schema_frozen() {
        let ctx = ExecutionContext {
            retry_count: 0,
            max_tokens: Some(1000),
            temperature: Some(0.7),
            capability_requirement: None,
        };
        let _ = ctx.retry_count;
        let _ = ctx.max_tokens;
        let _ = ctx.temperature;
        let _ = ctx.capability_requirement;
    }

    #[test]
    fn test_capability_requirement_schema_frozen() {
        let req = CapabilityRequirement {
            requires_tool_calling: true,
            requires_structured_output: false,
            requires_vision: true,
            min_context_window: 8192,
        };
        let _ = req.requires_tool_calling;
        let _ = req.requires_structured_output;
        let _ = req.requires_vision;
        let _ = req.min_context_window;
    }

    #[test]
    fn test_capability_requirement_none() {
        let req = CapabilityRequirement::none();
        assert!(!req.requires_tool_calling);
        assert_eq!(req.min_context_window, 0);
    }

    #[test]
    fn test_outlet_error_schema_frozen() {
        match ModelOutletError::NoProviderFound("test".to_string()) {
            ModelOutletError::NoProviderFound(_) => {}
            ModelOutletError::ProviderExecutionFailed(_) => {}
            ModelOutletError::NormalizationFailed(_) => {}
        }
    }

    // ── Structured Output ─────────────────────────────────────────────

    #[test]
    fn test_structured_output_text_variant() {
        let output = ModelStructuredOutput::Text("hello".to_string());
        let json = serde_json::to_string(&output).unwrap();
        let _: ModelStructuredOutput = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_structured_output_tool_call_variant() {
        let output = ModelStructuredOutput::ToolCall {
            tool_id: "search".to_string(),
            arguments: serde_json::json!({"query": "test"}),
        };
        let json = serde_json::to_string(&output).unwrap();
        let _: ModelStructuredOutput = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_canonical_response_with_structured_none_backward_compatible() {
        // A response with structured=None should serialize identically
        // to a response that predates the structured field (the field is null)
        let meta = ModelMetadata {
            provider_version: "1.0".to_string(),
            latency_ms: None,
        };
        let response = CanonicalModelResponse {
            response_text: "backward".to_string(),
            confidence: 0.8,
            referenced_snapshots: vec![],
            provider_id: "p1".to_string(),
            model_metadata: meta,
            structured: None,
        };
        let json = serde_json::to_string(&response).unwrap();
        // Verify structured is serialized as null (backward compatible)
        assert!(json.contains(r#""structured":null"#));
    }

    #[test]
    fn test_canonical_response_with_structured_tool_call() {
        let meta = ModelMetadata {
            provider_version: "1.0".to_string(),
            latency_ms: None,
        };
        let response = CanonicalModelResponse {
            response_text: "I will search for you".to_string(),
            confidence: 0.9,
            referenced_snapshots: vec![],
            provider_id: "test_provider".to_string(),
            model_metadata: meta,
            structured: Some(ModelStructuredOutput::ToolCall {
                tool_id: "web_search".to_string(),
                arguments: serde_json::json!({"query": "latest news"}),
            }),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains(r#""tool_id":"web_search""#));
        assert!(json.contains(r#""arguments""#));
    }

    #[test]
    fn test_structured_output_100_run_determinism() {
        let output = ModelStructuredOutput::ToolCall {
            tool_id: "search".to_string(),
            arguments: serde_json::json!({"query": "deterministic", "limit": 10}),
        };
        let json = serde_json::to_string(&output).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&output).unwrap(), json);
        }
    }

    #[test]
    fn test_canonical_response_with_structured_determinism() {
        let meta = ModelMetadata {
            provider_version: "1.0".to_string(),
            latency_ms: None,
        };
        let response = CanonicalModelResponse {
            response_text: "deterministic".to_string(),
            confidence: 0.95,
            referenced_snapshots: vec![],
            provider_id: "p1".to_string(),
            model_metadata: meta,
            structured: Some(ModelStructuredOutput::Text("fixed".to_string())),
        };
        let json = serde_json::to_string(&response).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&response).unwrap(), json);
        }
    }
}
