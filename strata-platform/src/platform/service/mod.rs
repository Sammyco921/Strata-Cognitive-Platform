// Strata Platform — Service Layer
//
// A thin transport layer over ExternalApi.
// Exposes deterministic snapshot contracts and ModelResponse to remote clients.
//
// ## Architecture
//
//   Client
//     ↓
//   Service Layer (transport only)
//     ↓
//   ExternalApi (authoritative platform integration boundary)
//     ↓
//   Snapshots
//
// ## Contract
// - Transport only — no business logic, no interpretation, no state derivation
// - All responses are serialized snapshot contracts or ModelResponse
// - ExternalApi remains the sole integration surface
// - The service layer is one of many consumers — never the system interface
//
// ## Endpoints
// - GET  /system               → SystemSnapshot
// - GET  /sessions             → Vec<SessionSnapshot>
// - GET  /sessions/{id}        → Option<SessionSnapshot>
// - GET  /traces/{id}          → Option<TraceSnapshot>
// - GET  /sessions/{id}/traces → Vec<TraceSnapshot>
// - GET  /execution/{id}       → Option<ExecutionSnapshot>
// - POST /chat                 → ModelResponse
// - POST /command              → CommandResult  (TODO: v0.11 — add endpoint handler)
//   Request: { "RunInput": "find nodes" }
//   Uses CommandApi internally:
//     let cmd = CommandApi::from_platform(&mut api);
//     match request { RunInput(i) => cmd.run(&i), ... }
//   See src/platform/command/ for CommandApi and CommandRequest types.

pub mod routes;
pub mod server;
pub mod types;
pub mod dashboard;

pub use server::serve;
pub use types::ServiceConfig;
pub use routes::HealthResponse;
pub use dashboard::get_dashboard;

#[cfg(test)]
mod tests {
    use crate::platform::api::public::PlatformApi;
    use crate::platform::external_api::ExternalApi;
    use crate::platform::model::{ModelResponse, ResponseType};
    use crate::platform::observability::{
        ExecutionSnapshot, SessionSnapshot, SystemSnapshot, TraceSnapshot,
    };

    fn make_api() -> PlatformApi {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api
    }

    // ── Deterministic serialization — identical snapshots → identical JSON ──

    #[test]
    fn test_system_snapshot_serialization_100_run() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let api = make_api();
            let ex = ExternalApi::from_platform(&api);
            let snap = ex.get_system_snapshot();
            let json = serde_json::to_string(&snap).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(&json, reference.as_ref().unwrap(), "run {}: SystemSnapshot JSON non-deterministic", i);
            }
        }
    }

    #[test]
    fn test_session_snapshot_serialization_100_run() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let api = make_api();
            let ex = ExternalApi::from_platform(&api);
            let sessions = ex.list_sessions();
            assert!(!sessions.is_empty());
            let json = serde_json::to_string(&sessions[0]).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(&json, reference.as_ref().unwrap(), "run {}: SessionSnapshot JSON non-deterministic", i);
            }
        }
    }

    #[test]
    fn test_trace_snapshot_serialization_100_run() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let api = make_api();
            let ex = ExternalApi::from_platform(&api);
            let traces = ex.list_traces("s1");
            assert!(!traces.is_empty());
            let json = serde_json::to_string(&traces[0]).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(&json, reference.as_ref().unwrap(), "run {}: TraceSnapshot JSON non-deterministic", i);
            }
        }
    }

    #[test]
    fn test_execution_snapshot_serialization_100_run() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let api = make_api();
            let ex = ExternalApi::from_platform(&api);
            let sys = ex.get_system_snapshot();
            let trace_id = sys.last_execution.as_ref().unwrap().trace_id.clone();
            let exec = ex.get_execution_snapshot(&trace_id).unwrap();
            let json = serde_json::to_string(&exec).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(&json, reference.as_ref().unwrap(), "run {}: ExecutionSnapshot JSON non-deterministic", i);
            }
        }
    }

    #[test]
    fn test_model_response_serialization_100_run() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let response = ModelResponse {
                response_type: ResponseType::Answer,
                content: "Test response content.".to_string(),
                referenced_snapshots: vec![],
                confidence: 0.95,
            };
            let json = serde_json::to_string(&response).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(&json, reference.as_ref().unwrap(), "run {}: ModelResponse JSON non-deterministic", i);
            }
        }
    }

    // ── Snapshot-only boundary: no kernel types in service responses ──

    #[test]
    fn test_service_returns_only_snapshot_types() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);

        let _sys: SystemSnapshot = ex.get_system_snapshot();
        let _session: Option<SessionSnapshot> = ex.get_session_snapshot("s1");
        let _trace: Option<TraceSnapshot> = ex.get_trace_snapshot("nonexistent");
        let _exec: Option<ExecutionSnapshot> = ex.get_execution_snapshot("nonexistent");
        let _sessions: Vec<SessionSnapshot> = ex.list_sessions();
        let _traces: Vec<TraceSnapshot> = ex.list_traces("s1");

        // ModelResponse must also serialize without kernel types
        let response = ModelResponse {
            response_type: ResponseType::Answer,
            content: "snapshot boundary test".to_string(),
            referenced_snapshots: vec![],
            confidence: 1.0,
        };
        let _json = serde_json::to_string(&response).unwrap();
        // If this compiles, all response types are external contracts only
    }

    #[test]
    fn test_health_response_structure() {
        use super::HealthResponse;
        let health = HealthResponse {
            status: "ok".to_string(),
            uptime_secs: 42,
            event_count: 3,
            coherence_score: 1.0,
            memory_success_rate: 0.9,
        };
        let json = serde_json::to_string(&health).unwrap();
        let parsed: HealthResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.status, "ok");
        assert_eq!(parsed.uptime_secs, 42);
        assert_eq!(parsed.event_count, 3);
        assert_eq!(parsed.coherence_score, 1.0);
        assert_eq!(parsed.memory_success_rate, 0.9);
    }
}

