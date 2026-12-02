// Strata Platform — ModelOutlet Normalization
//
// Normalizes raw provider output into the canonical CanonicalModelResponse format.
// All provider-specific output must pass through normalization before being
// returned to consumers. No consumer may access raw provider output directly.
//
// ## Contract
// - All normalization is deterministic (identical inputs → identical outputs)
// - No business logic is embedded in normalization
// - Provider output is treated as opaque text with metadata enrichment

use super::types::{CanonicalModelResponse, ModelMetadata, ModelOutletError, ModelRequest};

#[cfg(test)]
use crate::platform::model::ReferencedSnapshot;

/// Normalize a raw provider output string into a CanonicalModelResponse.
///
/// ## Deterministic behavior
/// This function adds metadata and enriches the response with the original
/// request context. It does not modify the content or add any interpretation.
///
/// ## Error handling
/// If the provider output is empty, normalization may return an error
/// or produce an empty response depending on configuration.
pub fn normalize_to_canonical(
    raw_text: String,
    provider_id: &str,
    metadata: ModelMetadata,
    request: &ModelRequest,
    confidence: f64,
) -> Result<CanonicalModelResponse, ModelOutletError> {
    Ok(CanonicalModelResponse {
        response_text: raw_text,
        confidence,
        referenced_snapshots: request.snapshots.clone(),
        provider_id: provider_id.to_string(),
        model_metadata: metadata,
        structured: None,
    })
}

/// Normalize an error into a canonical error response.
pub fn normalize_error(
    provider_id: &str,
    error: &ModelOutletError,
) -> CanonicalModelResponse {
    let msg = match error {
        ModelOutletError::NoProviderFound(id) => {
            format!("No provider found for request. Requested provider: {}", id)
        }
        ModelOutletError::ProviderExecutionFailed(e) => {
            format!("Provider execution failed: {}", e)
        }
        ModelOutletError::NormalizationFailed(e) => {
            format!("Response normalization failed: {}", e)
        }
    };

    CanonicalModelResponse {
        response_text: msg,
        confidence: 0.0,
        referenced_snapshots: vec![],
        provider_id: provider_id.to_string(),
        model_metadata: ModelMetadata {
            provider_version: "0.0".to_string(),
            latency_ms: None,
        },
        structured: None,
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
                confidence: 0.8,
            },
            snapshots: vec![],
            session_metadata: None,
            execution_context: None,
        }
    }

    #[test]
    fn test_normalize_basic() {
        let req = make_request();
        let result = normalize_to_canonical(
            "hello world".to_string(),
            "test_provider",
            ModelMetadata { provider_version: "1.0".to_string(), latency_ms: Some(42) },
            &req,
            0.9,
        ).unwrap();
        assert_eq!(result.response_text, "hello world");
        assert_eq!(result.provider_id, "test_provider");
        assert_eq!(result.model_metadata.provider_version, "1.0");
        assert_eq!(result.model_metadata.latency_ms, Some(42));
        assert_eq!(result.confidence, 0.9);
    }

    #[test]
    fn test_normalize_preserves_snapshots() {
        use crate::platform::observability::types::SystemSnapshot;
        let snap = SystemSnapshot {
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
        };
        let mut req = make_request();
        req.snapshots = vec![ReferencedSnapshot::System(snap)];
        let result = normalize_to_canonical(
            "response".to_string(),
            "p1",
            ModelMetadata { provider_version: "1.0".to_string(), latency_ms: None },
            &req,
            0.7,
        ).unwrap();
        assert_eq!(result.referenced_snapshots.len(), 1);
    }

    #[test]
    fn test_normalize_empty_text() {
        let req = make_request();
        let result = normalize_to_canonical(
            String::new(),
            "p1",
            ModelMetadata { provider_version: "1.0".to_string(), latency_ms: None },
            &req,
            0.0,
        ).unwrap();
        assert!(result.response_text.is_empty());
        assert_eq!(result.confidence, 0.0);
    }

    #[test]
    fn test_normalize_error_no_provider() {
        let err = ModelOutletError::NoProviderFound("missing".to_string());
        let result = normalize_error("system", &err);
        assert!(result.response_text.contains("missing"));
        assert_eq!(result.confidence, 0.0);
    }

    #[test]
    fn test_normalize_deterministic_100_runs() {
        let req = make_request();
        let reference = normalize_to_canonical(
            "deterministic".to_string(),
            "p1",
            ModelMetadata { provider_version: "1.0".to_string(), latency_ms: None },
            &req,
            0.8,
        ).unwrap();
        for _ in 0..100 {
            let result = normalize_to_canonical(
                "deterministic".to_string(),
                "p1",
                ModelMetadata { provider_version: "1.0".to_string(), latency_ms: None },
                &req,
                0.8,
            ).unwrap();
            assert_eq!(result.response_text, reference.response_text);
            assert_eq!(result.confidence, reference.confidence);
            assert_eq!(result.provider_id, reference.provider_id);
        }
    }
}
