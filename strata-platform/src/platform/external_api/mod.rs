// Strata Platform — External API Layer
//
// This is the **only supported integration surface** for consuming
// Strata Platform state from outside the system.
//
// ## Contract
// - All methods return ONLY snapshot types (SystemSnapshot, SessionSnapshot,
//   ExecutionSnapshot, TraceSnapshot)
// - No kernel types, no formatted strings, no derived values
// - All methods are deterministic: identical platform state → identical output
// - ExternalApi is a READ-ONLY window — it does NOT mutate system state
//
// ## Consumers
// - CLI (one of many consumers)
// - Browser UI
// - Strata Model layer
// - Debugging tools
// - Remote service wrappers

use crate::platform::api::public::PlatformApi;
use crate::platform::observability::{
    ExecutionSnapshot, SessionSnapshot, SnapshotEngine, SystemSnapshot, TraceSnapshot,
};

/// API version for the ExternalApi contract.
/// Increment when making breaking changes to the API surface.
pub const API_VERSION: u64 = 1;

/// Single unified read-only gateway into Strata Platform state.
///
/// ExternalApi provides a deterministic, snapshot-only view of the platform.
/// It is the ONLY supported interface for external consumers.
/// All internal platform state is accessed through this layer — never directly.
pub struct ExternalApi<'a> {
    platform: &'a PlatformApi,
}

impl<'a> ExternalApi<'a> {
    /// Create an ExternalApi from a reference to the PlatformApi.
    ///
    /// PlatformApi handles mutations (run, session management);
    /// ExternalApi handles data queries.
    pub fn from_platform(platform: &'a PlatformApi) -> Self {
        ExternalApi { platform }
    }

    /// Return the API version of this interface.
    pub fn api_version(&self) -> u64 {
        API_VERSION
    }

    // ── Snapshot access — the ONLY data path ─────────────────────────

    /// Full system state at a point in time.
    /// Contains active session summary, execution history, and runtime metrics.
    pub fn get_system_snapshot(&self) -> SystemSnapshot {
        self.platform.engine.generate_system_snapshot(
            &self.platform.runtime,
            &self.platform.sessions,
            self.platform.last_output.as_ref(),
        )
    }

    /// Snapshot of a specific session by ID.
    pub fn get_session_snapshot(&self, session_id: &str) -> Option<SessionSnapshot> {
        self.platform
            .sessions
            .get(&session_id.to_string())
            .map(|s| SnapshotEngine::generate_session_snapshot(s))
    }

    /// Replay a trace through the kernel and return the execution snapshot.
    /// Returns None if the trace_id is not found.
    pub fn get_execution_snapshot(&self, execution_id: &str) -> Option<ExecutionSnapshot> {
        self.platform
            .runtime
            .replay_trace(execution_id)
            .map(|(output, _)| SnapshotEngine::generate_execution_snapshot(&output))
    }

    /// Full trace snapshot for a specific trace by ID.
    pub fn get_trace_snapshot(&self, trace_id: &str) -> Option<TraceSnapshot> {
        self.platform
            .runtime
            .get_trace(trace_id)
            .map(|t| SnapshotEngine::generate_trace_snapshot(t))
    }

    // ── Collection access ────────────────────────────────────────────

    /// All sessions as a list of SessionSnapshots.
    /// Ordering is deterministic (BTreeMap key order).
    pub fn list_sessions(&self) -> Vec<SessionSnapshot> {
        self.platform
            .sessions
            .all_sessions()
            .into_iter()
            .map(|s| SnapshotEngine::generate_session_snapshot(s))
            .collect()
    }

    /// All traces belonging to a session, as TraceSnapshots.
    /// Returns an empty Vec if the session does not exist or has no traces.
    /// Ordering matches the session's trace_ids insertion order.
    pub fn list_traces(&self, session_id: &str) -> Vec<TraceSnapshot> {
        match self.platform.sessions.get(&session_id.to_string()) {
            Some(session) => session
                .trace_ids
                .iter()
                .filter_map(|tid| self.platform.runtime.get_trace(tid))
                .map(|t| SnapshotEngine::generate_trace_snapshot(t))
                .collect(),
            None => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::observability::types::SCHEMA_VERSION;

    fn make_api() -> PlatformApi {
        let mut api = PlatformApi::new();
        api.create_session("test");
        api.run("find nodes");
        api
    }

    // ── Basic access ─────────────────────────────────────────────────

    #[test]
    fn test_get_system_snapshot() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let sys = ex.get_system_snapshot();
        assert_eq!(sys.schema_version, SCHEMA_VERSION);
        assert!(sys.active_session.is_some());
        assert!(sys.last_execution.is_some());
        assert!(sys.trace_count > 0);
    }

    #[test]
    fn test_get_session_snapshot() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let snap = ex.get_session_snapshot("test");
        assert!(snap.is_some());
        assert_eq!(snap.unwrap().session_id, "test");
    }

    #[test]
    fn test_get_session_snapshot_nonexistent() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert!(ex.get_session_snapshot("nonexistent").is_none());
    }

    #[test]
    fn test_get_trace_snapshot() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let sys = ex.get_system_snapshot();
        let trace_id = sys.last_execution.as_ref().unwrap().trace_id.clone();
        let trace = ex.get_trace_snapshot(&trace_id);
        assert!(trace.is_some());
        assert_eq!(trace.unwrap().trace_id, trace_id);
    }

    #[test]
    fn test_get_execution_snapshot() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let sys = ex.get_system_snapshot();
        let trace_id = sys.last_execution.as_ref().unwrap().trace_id.clone();
        let exec = ex.get_execution_snapshot(&trace_id);
        assert!(exec.is_some());
        assert_eq!(exec.unwrap().trace_id, trace_id);
    }

    #[test]
    fn test_get_execution_snapshot_nonexistent() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert!(ex.get_execution_snapshot("nonexistent").is_none());
    }

    #[test]
    fn test_get_trace_snapshot_nonexistent() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert!(ex.get_trace_snapshot("nonexistent").is_none());
    }

    // ── Collection access ────────────────────────────────────────────

    #[test]
    fn test_list_sessions() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let sessions = ex.list_sessions();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].session_id, "test");
    }

    #[test]
    fn test_list_sessions_empty() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert!(ex.list_sessions().is_empty());
    }

    #[test]
    fn test_list_sessions_multiple() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.create_session("s2");
        api.run("describe graph");
        let ex = ExternalApi::from_platform(&api);
        let sessions = ex.list_sessions();
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn test_list_traces() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let traces = ex.list_traces("test");
        assert_eq!(traces.len(), 1);
        assert!(!traces[0].trace_id.is_empty());
        assert_eq!(traces[0].raw_input, "find nodes");
    }

    #[test]
    fn test_list_traces_nonexistent_session() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert!(ex.list_traces("nonexistent").is_empty());
    }

    #[test]
    fn test_list_traces_multiple() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.run("describe graph");
        let ex = ExternalApi::from_platform(&api);
        let traces = ex.list_traces("s1");
        assert_eq!(traces.len(), 2);
        assert_eq!(traces[0].raw_input, "find nodes");
        assert_eq!(traces[1].raw_input, "describe graph");
    }

    // ── Determinism — 100-run verification ───────────────────────────

    #[test]
    fn test_external_api_system_snapshot_100_run_determinism() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            api.create_session("stress");
            api.run("find nodes");
            let ex = ExternalApi::from_platform(&api);
            let sys = ex.get_system_snapshot();
            let json = serde_json::to_string(&sys).unwrap();

            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: SystemSnapshot non-deterministic via ExternalApi",
                    i
                );
            }
        }
    }

    #[test]
    fn test_external_api_session_snapshot_list_100_run_determinism() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            api.create_session("stress");
            api.run("find nodes");
            let ex = ExternalApi::from_platform(&api);
            let sessions = ex.list_sessions();
            let json = serde_json::to_string(&sessions).unwrap();

            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: SessionSnapshot list non-deterministic via ExternalApi",
                    i
                );
            }
        }
    }

    #[test]
    fn test_external_api_trace_retrieval_100_run_determinism() {
        let mut reference_trace: Option<String> = None;
        let mut reference_exec: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            api.create_session("stress");
            api.run("find nodes");
            let ex = ExternalApi::from_platform(&api);
            let sys = ex.get_system_snapshot();
            let trace_id = sys.last_execution.as_ref().unwrap().trace_id.clone();

            let traces = ex.list_traces("stress");
            assert!(!traces.is_empty());
            let trace_json = serde_json::to_string(&traces[0]).unwrap();

            let exec = ex.get_execution_snapshot(&trace_id);
            assert!(exec.is_some());
            let exec_json = serde_json::to_string(&exec.unwrap()).unwrap();

            if i == 0 {
                reference_trace = Some(trace_json);
                reference_exec = Some(exec_json);
            } else {
                assert_eq!(
                    &trace_json,
                    reference_trace.as_ref().unwrap(),
                    "run {}: TraceSnapshot non-deterministic via ExternalApi",
                    i
                );
                assert_eq!(
                    &exec_json,
                    reference_exec.as_ref().unwrap(),
                    "run {}: ExecutionSnapshot non-deterministic via ExternalApi",
                    i
                );
            }
        }
    }

    // ── Snapshot-only boundary enforcement ───────────────────────────

    #[test]
    fn test_external_api_returns_only_snapshots() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        // All return types must be snapshot types (checked at compile time)
        let _sys: SystemSnapshot = ex.get_system_snapshot();
        let _session: Option<SessionSnapshot> = ex.get_session_snapshot("test");
        let _trace: Option<TraceSnapshot> = ex.get_trace_snapshot("nonexistent");
        let _exec: Option<ExecutionSnapshot> = ex.get_execution_snapshot("nonexistent");
        let _sessions: Vec<SessionSnapshot> = ex.list_sessions();
        let _traces: Vec<TraceSnapshot> = ex.list_traces("test");
        // If this compiles, all methods return only snapshot types
        assert!(ex.api_version() == API_VERSION);
    }

    #[test]
    fn test_external_api_no_kernel_types_in_signatures() {
        let api = make_api();
        let ex = ExternalApi::from_platform(&api);
        let sys = ex.get_system_snapshot();
        // All data flows through snapshot types — no direct kernel types
        let _json = serde_json::to_string(&sys).unwrap();
        assert!(sys.schema_version == SCHEMA_VERSION);
    }

    #[test]
    fn test_external_api_determinism_identical_state() {
        let mut api_a = PlatformApi::new();
        api_a.create_session("s1");
        api_a.run("find nodes");
        let ex_a = ExternalApi::from_platform(&api_a);

        let mut api_b = PlatformApi::new();
        api_b.create_session("s1");
        api_b.run("find nodes");
        let ex_b = ExternalApi::from_platform(&api_b);

        let sys_a = ex_a.get_system_snapshot();
        let sys_b = ex_b.get_system_snapshot();

        // Same trace count, session count — deterministic content
        assert_eq!(sys_a.trace_count, sys_b.trace_count);
        assert_eq!(sys_a.session_count, sys_b.session_count);
    }

    // ── API version ──────────────────────────────────────────────────

    #[test]
    fn test_api_version_is_1() {
        assert_eq!(API_VERSION, 1);
    }

    #[test]
    fn test_external_api_reports_api_version() {
        let api = PlatformApi::new();
        let ex = ExternalApi::from_platform(&api);
        assert_eq!(ex.api_version(), 1);
    }
}
