use crate::platform::observability::{
    ExecutionSnapshot, SessionSnapshot, SnapshotEngine, SystemSnapshot, TraceSnapshot,
};
use crate::platform::runtime::engine::PlatformRuntime;
use crate::platform::runtime::kernel_bridge::CognitionSystemOutput;
use crate::platform::runtime::types::KernelCall;
use crate::platform::session::manager::SessionManager;
use crate::platform::session::types::Session;

/// A full-state snapshot of PlatformApi that can be restored on failure.
///
/// Captures the runtime, sessions, snapshot engine, and last output.
/// Restoration is instant — the full PlatformApi is swapped back.
/// Does NOT call the kernel during either capture or restore.
#[derive(Clone)]
pub struct PlatformCheckpoint {
    pub(crate) runtime: PlatformRuntime,
    pub(crate) sessions: SessionManager,
    pub(crate) engine: SnapshotEngine,
    pub(crate) last_output: Option<CognitionSystemOutput>,
}

/// Internal mutation layer for Strata Platform.
///
/// PlatformApi handles state mutations (execution, session management).
/// For data queries, use `external()` to obtain an `ExternalApi` — the
/// ONLY supported interface for consuming platform state.
///
/// ## Contract
/// - Every `get_*_snapshot()` method returns a serializable snapshot struct
/// - No method returns formatted strings, kernel types, or runtime internals
/// - Session management methods are administrative (state mutation only)
/// - The snapshot types (SystemSnapshot, SessionSnapshot, ExecutionSnapshot,
///   TraceSnapshot) are the stable external contract — do NOT depend on internals
///
/// ## Usage
/// ```ignore
/// let mut api = PlatformApi::new();
/// api.run("find nodes");
/// let sys = api.external().get_system_snapshot();
/// ```
pub struct PlatformApi {
    pub(crate) runtime: PlatformRuntime,
    pub(crate) sessions: SessionManager,
    pub(crate) engine: SnapshotEngine,
    pub(crate) last_output: Option<CognitionSystemOutput>,
}

impl PlatformApi {
    pub fn new() -> Self {
        PlatformApi {
            runtime: PlatformRuntime::new(),
            sessions: SessionManager::new(),
            engine: SnapshotEngine::new(),
            last_output: None,
        }
    }

    // ── Execution — pure side effect ──

    /// Execute a cognition pipeline run.
    /// After calling this, use `get_system_snapshot()` or `get_trace_snapshot()`
    /// to retrieve the results as structured data.
    pub fn run(&mut self, input: &str) {
        let call = KernelCall::new(input);
        let result = self.runtime.run(call);
        self.last_output = Some(result.output.clone());
        if let Some(session) = self.sessions.current_session_mut() {
            session.add_trace(result.trace_id.clone());
            session.record_entry(input.to_string(), result.trace_id.clone());
            if let Some(rt) = self.runtime.traces().last() {
                session.record_goal_snapshot(rt.trace_id.clone(), result.output.updated_goal_state.clone());
                session.record_memory_snapshot(rt.trace_id.clone(), result.output.memory_snapshot.clone());
            }
        }
    }

    // ── Session management — administration, not data ──

    pub fn create_session(&mut self, id: &str) {
        self.sessions.create_session(id.to_string());
    }

    pub fn resume_session(&mut self, id: &str) -> bool {
        self.sessions.resume_session(&id.to_string()).is_some()
    }

    pub fn current_session(&self) -> Option<&Session> {
        self.sessions.current_session()
    }

    /// Return the number of sessions. Used for `session_count` in SystemSnapshot.
    pub fn session_count(&self) -> usize {
        self.sessions.session_count()
    }

    // ── Snapshot API — the ONLY data access path ──

    /// Full system state at a point in time.
    /// Contains active session summary, execution history, and runtime metrics.
    pub fn get_system_snapshot(&self) -> SystemSnapshot {
        self.engine.generate_system_snapshot(
            &self.runtime,
            &self.sessions,
            self.last_output.as_ref(),
        )
    }

    /// Snapshot of a specific session by ID.
    pub fn get_session_snapshot(&self, session_id: &str) -> Option<SessionSnapshot> {
        self.sessions.get(&session_id.to_string())
            .map(|s| SnapshotEngine::generate_session_snapshot(s))
    }

    /// Lightweight trace summary for a specific trace.
    pub fn get_trace_snapshot(&self, trace_id: &str) -> Option<TraceSnapshot> {
        self.runtime.get_trace(trace_id).map(SnapshotEngine::generate_trace_snapshot)
    }

    /// Replay a trace through the kernel and return the execution snapshot
    /// plus a boolean indicating whether replay matches the original.
    pub fn get_execution_snapshot(&self, trace_id: &str) -> Option<(ExecutionSnapshot, bool)> {
        self.runtime.replay_trace(trace_id).map(|(output, matches)| {
            (SnapshotEngine::generate_execution_snapshot(&output), matches)
        })
    }

    /// Create a read-only ExternalApi view into this platform instance.
    /// ExternalApi is the ONLY supported interface for external data consumption.
    /// Use this for all data queries; keep PlatformApi for mutations.
    pub fn external(&self) -> crate::platform::external_api::ExternalApi<'_> {
        crate::platform::external_api::ExternalApi::from_platform(self)
    }

    /// Verify that a stored trace replays reproducibly through the kernel.
    /// Returns a field-level diff; `reproducible` is true when identical.
    pub fn verify_trace(&self, trace_id: &str) -> Option<crate::platform::runtime::kernel_bridge::ReplayDiff> {
        self.runtime
            .get_trace(trace_id)
            .map(crate::platform::runtime::kernel_bridge::verify_trace_record)
    }

    /// Export a session into a portable, serializable bundle.
    pub fn export_session(&self, session_id: &str) -> Option<crate::platform::session::portable::SessionBundle> {
        crate::platform::session::portable::export_session(self, session_id)
    }

    /// Import a portable session bundle (replaces any session with the same id).
    pub fn import_session(&mut self, bundle: crate::platform::session::portable::SessionBundle) -> Result<(), String> {
        crate::platform::session::portable::import_session(self, bundle)
    }

    /// Load the active policy rules (from config path, or a permissive default).
    pub fn policy_rules(&self) -> Vec<crate::platform::runtime::kernel_bridge::PolicyRule> {
        use crate::platform::runtime::kernel_bridge::{load_rules_from_file, PolicyRule, StrataConfig};
        let config = StrataConfig::load();
        if let Some(path) = config.policy_rules_path {
            if let Ok(rules) = load_rules_from_file(&path) {
                return rules;
            }
        }
        vec![PolicyRule::new("R001")]
    }

    /// Dry-run policy evaluation for a raw input (no kernel mutation).
    pub fn simulate_policy(&self, input: &str) -> crate::platform::runtime::kernel_bridge::SimOutcome {
        let rules = self.policy_rules();
        crate::platform::runtime::kernel_bridge::simulate_input(input, &rules)
    }

    // ── Snapshot checkpoint / rollback ────────────────────────────

    /// Capture the current platform state for potential rollback.
    /// The checkpoint is pure data — no kernel is called.
    pub fn checkpoint(&self) -> PlatformCheckpoint {
        PlatformCheckpoint {
            runtime: self.runtime.clone(),
            sessions: self.sessions.clone(),
            engine: self.engine.clone(),
            last_output: self.last_output.clone(),
        }
    }

    /// Restore platform state from a checkpoint.
    /// Replaces runtime, sessions, engine, and last_output atomically.
    /// Does NOT touch the kernel.
    pub fn restore(&mut self, checkpoint: PlatformCheckpoint) {
        self.runtime = checkpoint.runtime;
        self.sessions = checkpoint.sessions;
        self.engine = checkpoint.engine;
        self.last_output = checkpoint.last_output;
    }
}

impl Default for PlatformApi {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::observability::types::SCHEMA_VERSION;

    #[test]
    fn test_api_run_increments_trace_count() {
        let mut api = PlatformApi::new();
        assert_eq!(api.external().get_system_snapshot().trace_count, 0);
        api.run("find nodes");
        assert_eq!(api.external().get_system_snapshot().trace_count, 1);
    }

    #[test]
    fn test_api_session_flow() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        assert!(api.current_session().is_some());
        api.run("find nodes");
        assert_eq!(api.current_session().unwrap().trace_ids.len(), 1);
        assert_eq!(api.current_session().unwrap().metadata.kernel_call_count, 1);
    }

    #[test]
    fn test_api_determinism() {
        let mut a = PlatformApi::new();
        let mut b = PlatformApi::new();
        let mut c = PlatformApi::new();
        a.run("find nodes");
        b.run("find nodes");
        c.run("find nodes");
        let sys_a = a.external().get_system_snapshot();
        let sys_b = b.external().get_system_snapshot();
        let sys_c = c.external().get_system_snapshot();
        assert_eq!(sys_a.trace_count, sys_b.trace_count);
        assert_eq!(sys_b.trace_count, sys_c.trace_count);
    }

    #[test]
    fn test_api_resume_session() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.create_session("s2");
        assert_eq!(api.current_session().unwrap().id, "s2");
        assert!(api.resume_session("s1"));
        assert_eq!(api.current_session().unwrap().id, "s1");
    }

    #[test]
    fn test_api_system_snapshot() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        let snap = api.get_system_snapshot();
        assert_eq!(snap.schema_version, SCHEMA_VERSION);
        assert!(snap.active_session.is_some());
        assert_eq!(snap.active_session.as_ref().unwrap().session_id, "s1");
        assert!(snap.last_execution.is_none());
    }

    #[test]
    fn test_api_execution_snapshot_after_run() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let snap = api.get_system_snapshot();
        assert!(snap.last_execution.is_some());
        let exec = snap.last_execution.unwrap();
        assert_eq!(exec.schema_version, SCHEMA_VERSION);
        assert!(!exec.trace_id.is_empty());
    }

    #[test]
    fn test_api_trace_snapshot() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let snap = api.get_system_snapshot();
        let trace_id = snap.last_execution.as_ref().unwrap().trace_id.clone();
        let trace = api.get_trace_snapshot(&trace_id);
        assert!(trace.is_some());
        assert_eq!(trace.unwrap().trace_id, trace_id);
    }

    #[test]
    fn test_api_replay_snapshot() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let snap = api.get_system_snapshot();
        let trace_id = snap.last_execution.as_ref().unwrap().trace_id.clone();
        let replay = api.get_execution_snapshot(&trace_id);
        assert!(replay.is_some());
        let (_snap, matches) = replay.unwrap();
        assert!(matches);
    }

    #[test]
    fn test_api_session_continuity() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.create_session("s2");
        api.run("describe graph");
        assert_eq!(api.current_session().unwrap().id, "s2");
        assert!(api.resume_session("s1"));
        assert_eq!(api.current_session().unwrap().id, "s1");
        assert_eq!(api.current_session().unwrap().trace_ids.len(), 1);
    }

    #[test]
    fn test_api_run_records_goals_and_memory() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let session = api.current_session().unwrap();
        assert!(!session.goal_snapshots.is_empty());
        assert!(!session.memory_snapshots.is_empty());
    }

    #[test]
    fn test_api_get_session_snapshot() {
        let mut api = PlatformApi::new();
        api.create_session("test_session");
        api.run("find nodes");
        let snap = api.get_session_snapshot("test_session");
        assert!(snap.is_some());
        assert_eq!(snap.unwrap().session_id, "test_session");
    }

    #[test]
    fn test_api_get_session_snapshot_nonexistent() {
        let api = PlatformApi::new();
        assert!(api.get_session_snapshot("nonexistent").is_none());
    }

    #[test]
    fn test_api_returns_only_snapshots_no_strings() {
        // Verify all get_* methods return structured types, not strings
        let api = PlatformApi::new();
        let sys: SystemSnapshot = api.get_system_snapshot();
        let _json = serde_json::to_string(&sys).unwrap();
        // If this compiles, the API is returning snapshots, not strings
        assert!(sys.schema_version == SCHEMA_VERSION);
    }

    #[test]
    fn test_api_snapshot_purity_no_formatting() {
        let mut api = PlatformApi::new();
        api.run("find nodes");
        let snap = api.get_system_snapshot();
        // Snapshot must be serializable — no Display, no formatting embedded
        let _ = serde_json::to_string(&snap).unwrap();
        // Verify no last_execution formatting happened (it's raw data)
        if let Some(ref exec) = snap.last_execution {
            assert!(!exec.trace_id.is_empty());
            assert!(exec.stage_count > 0);
        }
    }

    // ── Full system 100-run stress test ─────────────────────────────

    // ── Snapshot checkpoint / rollback ─────────────────────────────

    #[test]
    fn test_checkpoint_captures_state() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let cp = api.checkpoint();
        let sys = api.get_system_snapshot();
        assert_eq!(cp.sessions.session_count(), sys.session_count);
        assert_eq!(cp.runtime.trace_count(), sys.trace_count);
    }

    #[test]
    fn test_restore_rolls_back_run() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let cp = api.checkpoint();
        api.run("describe graph");
        assert_eq!(api.get_system_snapshot().trace_count, 2);
        api.restore(cp);
        assert_eq!(api.get_system_snapshot().trace_count, 1);
    }

    #[test]
    fn test_restore_rolls_back_session_creation() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        let cp = api.checkpoint();
        api.create_session("s2");
        assert_eq!(api.get_system_snapshot().session_count, 2);
        api.restore(cp);
        let sys = api.get_system_snapshot();
        assert_eq!(sys.session_count, 1);
        assert_eq!(sys.active_session.unwrap().session_id, "s1");
    }

    #[test]
    fn test_checkpoint_restore_idempotent() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        let cp1 = api.checkpoint();
        let snap1 = api.get_system_snapshot();
        api.restore(cp1);
        let snap2 = api.get_system_snapshot();
        assert_eq!(
            serde_json::to_string(&snap1).unwrap(),
            serde_json::to_string(&snap2).unwrap(),
        );
    }

    #[test]
    fn test_checkpoint_does_not_touch_kernel() {
        // Just capturing a checkpoint should not call the kernel
        let api = PlatformApi::new();
        let cp = api.checkpoint();
        assert_eq!(cp.runtime.trace_count(), 0);
    }

    #[test]
    fn test_full_system_100_run_determinism() {
        // Run 100 independent full-system cycles and verify snapshot equality
        let mut reference: Option<String> = None;

        for i in 0..100 {
            let mut api = PlatformApi::new();
            api.create_session("stress");
            api.run("find nodes");

            let sys = api.get_system_snapshot();
            let trace_id = sys.last_execution.as_ref().map(|e| e.trace_id.clone()).unwrap();
            let trace = api.get_trace_snapshot(&trace_id);
            let exec = api.get_execution_snapshot(&trace_id);

            // All snapshot types must be present
            assert!(trace.is_some(), "run {}: trace snapshot missing", i);
            assert!(exec.is_some(), "run {}: execution snapshot missing", i);

            // Verify schema version on all snapshots
            assert_eq!(sys.schema_version, SCHEMA_VERSION, "run {}: system schema", i);
            assert_eq!(trace.unwrap().schema_version, SCHEMA_VERSION, "run {}: trace schema", i);
            let (exec_snap, matches) = exec.unwrap();
            assert!(matches, "run {}: replay mismatch", i);
            assert_eq!(exec_snap.schema_version, SCHEMA_VERSION, "run {}: exec schema", i);

            // All snapshots must be independently serializable
            let _sys_json = serde_json::to_string(&sys).unwrap();
            let _exec_json = serde_json::to_string(&exec_snap).unwrap();

            // Verify system snapshot invariants
            assert!(sys.trace_count > 0, "run {}: trace_count", i);
            assert!(sys.session_count > 0, "run {}: session_count", i);
            assert!(sys.active_session.is_some(), "run {}: active_session", i);

            // Store first serialization as reference
            if i == 0 {
                reference = Some(serde_json::to_string(&exec_snap).unwrap());
            } else {
                // All subsequent runs must produce identical snapshots
                let current = serde_json::to_string(&exec_snap).unwrap();
                assert_eq!(
                    &current,
                    reference.as_ref().unwrap(),
                    "run {}: ExecutionSnapshot non-deterministic", i
                );
            }
        }
    }
}
