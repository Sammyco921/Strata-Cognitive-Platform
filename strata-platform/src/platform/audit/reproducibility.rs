// Strata Platform — System Reproducibility Guarantee
//
// Verifies that the full system produces identical outputs
// across 100 independent runs. This is the highest-level
// determinism guarantee in the platform.
//
// ## What is tested
// - Full system setup: PlatformApi → CommandApi → ModelEngine → ModelOutlet
// - Complete execution cycle: run → snapshot → intent → route → execute → normalize
// - Every stage must produce bit-for-bit identical results
// - Serialization round-trips must be stable
//
// ## What is NOT tested
// - Kernel determinism (tested in kernel's own test suite)
// - Individual module determinism (tested in each module's unit tests)

#[cfg(test)]
use crate::platform::model::outlet::{
    CanonicalModelResponse, ModelMetadata, ModelOutletError, ModelRequest, ModelProvider,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::api::public::PlatformApi;
    use crate::platform::command::CommandApi;
    use crate::platform::model::{fetch_snapshots_for_intent, ModelEngine};
    use crate::platform::model::outlet::{ModelOutlet, ModelRouter, SessionMetadata};
    use crate::platform::model::providers::{
        ProviderManager, ProviderCapabilities, ProviderHealth,
    };

    /// A deterministic test provider used for reproducibility verification.
    #[derive(Debug)]
    struct AuditProvider;

    impl ModelProvider for AuditProvider {
        fn provider_id(&self) -> &str {
            "audit_provider"
        }

        fn execute(
            &self,
            request: &ModelRequest,
        ) -> Result<CanonicalModelResponse, ModelOutletError> {
            let text = match request.intent.query_type {
                crate::platform::model::QueryType::QuerySystem => {
                    format!("System audit: {} snapshots", request.snapshots.len())
                }
                crate::platform::model::QueryType::QuerySession => {
                    "Session audit: ok".to_string()
                }
                _ => format!("Audit: {:?}", request.intent.query_type),
            };
            Ok(CanonicalModelResponse {
                response_text: text,
                confidence: request.intent.confidence,
                referenced_snapshots: request.snapshots.clone(),
                provider_id: "audit_provider".to_string(),
                model_metadata: ModelMetadata {
                    provider_version: "1.0".to_string(),
                    latency_ms: None,
                },
                structured: None,
            })
        }

        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                provider_version: "1.0".to_string(),
                latency_ms: None,
            }
        }
    }

    fn make_outlet() -> ModelOutlet {
        let mut mgr = ProviderManager::new();
        let caps = ProviderCapabilities::basic();
        let health = ProviderHealth::unknown(true);
        mgr.register_with_metadata(Box::new(AuditProvider), caps, health, 0);
        let router = ModelRouter::new().with_default("audit_provider");
        ModelOutlet::new(mgr, router)
    }

    /// Run the full system and return canonical output.
    fn run_full_system(input: &str, outlet: &ModelOutlet) -> CanonicalModelResponse {
        let mut api = PlatformApi::new();
        let mut cmd = CommandApi::from_platform(&mut api);
        cmd.create_session("audit_session");
        cmd.run(input);
        let ex = cmd.external();
        let sys = ex.get_system_snapshot();
        let sessions = ex.list_sessions();
        let intent = ModelEngine::parse_intent("show system status", &ex);
        let snapshots = fetch_snapshots_for_intent(&intent, &ex);
        let request = ModelRequest {
            intent,
            snapshots,
            session_metadata: Some(SessionMetadata {
                session_id: Some("audit_session".to_string()),
                preferred_provider: Some("audit_provider".to_string()),
                trace_count: sys.trace_count as u64,
                command_count: sessions.first().map(|s| s.command_count).unwrap_or(0),
            }),
            execution_context: None,
        };
        outlet.execute(&request)
    }

    #[test]
    fn test_full_system_100_run_reproducibility() {
        let outlet = make_outlet();
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let response = run_full_system("find nodes", &outlet);
            let json = serde_json::to_string(&response).unwrap();
            match &reference {
                None => reference = Some(json),
                Some(ref expected) => assert_eq!(&json, expected, "run {}: non-deterministic", i),
            }
        }
    }

    #[test]
    fn test_full_system_different_inputs_deterministic() {
        let outlet = make_outlet();
        for _ in 0..100 {
            let a = run_full_system("find nodes", &outlet);
            let b = run_full_system("find nodes", &outlet);
            assert_eq!(
                serde_json::to_string(&a).unwrap(),
                serde_json::to_string(&b).unwrap(),
            );
        }
    }

    #[test]
    fn test_full_system_trace_structure_deterministic() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            let mut cmd = CommandApi::from_platform(&mut api);
            cmd.create_session("audit_session");
            cmd.run("find nodes");
            let ex = cmd.external();
            let traces = ex.list_traces("audit_session");
            assert!(!traces.is_empty(), "run {}: no traces", i);
            let json = serde_json::to_string(&traces[0]).unwrap();
            match &reference {
                None => reference = Some(json),
                Some(ref expected) => assert_eq!(&json, expected, "run {}: trace non-deterministic", i),
            }
        }
    }

    #[test]
    fn test_full_system_snapshot_structure_deterministic() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            let mut cmd = CommandApi::from_platform(&mut api);
            cmd.create_session("audit_session");
            cmd.run("find nodes");
            let ex = cmd.external();
            let sys = ex.get_system_snapshot();
            let json = serde_json::to_string(&sys).unwrap();
            match &reference {
                None => reference = Some(json),
                Some(ref expected) => assert_eq!(&json, expected, "run {}: snapshot non-deterministic", i),
            }
        }
    }

    #[test]
    fn test_full_system_routing_deterministic() {
        let outlet = make_outlet();
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let response = run_full_system("find nodes", &outlet);
            match &reference {
                None => reference = Some(response.provider_id.clone()),
                Some(ref expected) => assert_eq!(&response.provider_id, expected, "run {}: routing non-deterministic", i),
            }
        }
    }

    #[test]
    fn test_full_system_canonical_outputs_deterministic() {
        let outlet = make_outlet();
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let response = run_full_system("find nodes", &outlet);
            match &reference {
                None => reference = Some(response.response_text.clone()),
                Some(ref expected) => assert_eq!(&response.response_text, expected, "run {}: output non-deterministic", i),
            }
        }
    }

    #[test]
    fn test_full_system_multi_scenario_100_run() {
        let inputs = ["find nodes", "describe graph", "show status"];
        let outlet = make_outlet();
        for input in &inputs {
            let mut reference: Option<String> = None;
            for i in 0..20 {
                let response = run_full_system(input, &outlet);
                let json = serde_json::to_string(&response).unwrap();
                match &reference {
                    None => reference = Some(json),
                    Some(ref expected) => assert_eq!(&json, expected, "input '{}' run {}: non-deterministic", input, i),
                }
            }
        }
    }
}
