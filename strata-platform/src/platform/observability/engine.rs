use std::cell::Cell;

use crate::platform::runtime::engine::PlatformRuntime;
use crate::platform::runtime::kernel_bridge::{CognitionSystemOutput, TraceRecord};
use crate::platform::session::manager::SessionManager;
use crate::platform::session::types::Session;

use super::types::*;

/// Central hub for constructing all snapshot types.
/// Owns the `generated_at_sequence` counter and ensures every
/// `SystemSnapshot` carries an incrementing sequence number.
#[derive(Debug, Clone)]
pub struct SnapshotEngine {
    generated_at_sequence: Cell<u64>,
}

impl SnapshotEngine {
    pub fn new() -> Self {
        SnapshotEngine { generated_at_sequence: Cell::new(0) }
    }

    /// Build a full system snapshot from runtime + session state + last execution output.
    /// Increments the internal sequence counter on each call.
    pub fn generate_system_snapshot(
        &self,
        runtime: &PlatformRuntime,
        sessions: &SessionManager,
        last_output: Option<&CognitionSystemOutput>,
    ) -> SystemSnapshot {
        let seq = self.generated_at_sequence.get() + 1;
        self.generated_at_sequence.set(seq);
        let memory = runtime.memory_snapshot();
        let goals = runtime.goal_state();

        SystemSnapshot {
            schema_version: SCHEMA_VERSION,
            generated_at_sequence: seq,
            active_session: sessions.current_session().map(Self::generate_session_snapshot),
            session_count: sessions.session_count(),
            trace_count: runtime.trace_count(),
            memory_summary: MemorySummary::from_memory_snapshot(memory),
            goal_summary: GoalSummary::from_goal_state(goals),
            last_execution: last_output.map(ExecutionSnapshot::from_output),
        }
    }

    /// Build a snapshot of a single session — derives summary fields from the session history.
    pub fn generate_session_snapshot(session: &Session) -> SessionSnapshot {
        let last_trace_id = session.trace_ids.last().cloned().unwrap_or_default();
        let last_input = session.history.last().map(|e| e.input.clone()).unwrap_or_default();
        let memory_snapshot = session.memory_snapshots.last().map(|e| e.snapshot.clone());
        let goal_snapshot = session.goal_snapshots.last().map(|e| e.state.clone());

        SessionSnapshot {
            schema_version: SCHEMA_VERSION,
            session_id: session.id.clone(),
            status: session.status,
            command_count: session.metadata.kernel_call_count,
            trace_count: session.trace_ids.len(),
            last_trace_id,
            last_input,
            memory_snapshot,
            goal_snapshot,
            goal_snapshots: session.goal_snapshots.clone(),
            memory_snapshots: session.memory_snapshots.clone(),
        }
    }

    pub fn generate_execution_snapshot(output: &CognitionSystemOutput) -> ExecutionSnapshot {
        ExecutionSnapshot::from_output(output)
    }

    pub fn generate_trace_snapshot(trace: &TraceRecord) -> TraceSnapshot {
        TraceSnapshot::from_trace(trace)
    }

    pub fn generated_at_sequence(&self) -> u64 {
        self.generated_at_sequence.get()
    }
}

impl Default for SnapshotEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::runtime::engine::PlatformRuntime;
    use crate::platform::session::manager::SessionManager;

    #[test]
    fn test_engine_sequence_increments() {
        let engine = SnapshotEngine::new();
        let runtime = PlatformRuntime::new();
        let sessions = SessionManager::new();
        assert_eq!(engine.generated_at_sequence(), 0);
        let _snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        assert_eq!(engine.generated_at_sequence(), 1);
        let _snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        assert_eq!(engine.generated_at_sequence(), 2);
    }

    #[test]
    fn test_engine_system_snapshot_has_active_session_when_available() {
        let engine = SnapshotEngine::new();
        let mut sessions = SessionManager::new();
        let runtime = PlatformRuntime::new();
        sessions.create_session("test_session".to_string());
        let snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        assert_eq!(snap.session_count, 1);
        assert!(snap.active_session.is_some());
        assert_eq!(snap.active_session.unwrap().session_id, "test_session");
    }

    #[test]
    fn test_engine_session_snapshot_tracks_command_count() {
        let mut sessions = SessionManager::new();
        sessions.create_session("s1".to_string());
        let session = sessions.current_session().unwrap();
        let snap = SnapshotEngine::generate_session_snapshot(session);
        assert_eq!(snap.session_id, "s1");
        assert_eq!(snap.command_count, 0);
        assert_eq!(snap.trace_count, 0);
        assert_eq!(snap.last_trace_id, "");
        assert_eq!(snap.last_input, "");
    }

    #[test]
    fn test_engine_session_snapshot_with_history() {
        let mut sessions = SessionManager::new();
        sessions.create_session("s1".to_string());
        let session = sessions.current_session_mut().unwrap();
        session.add_trace("t1".to_string());
        session.record_entry("hello".to_string(), "t1".to_string());
        session.add_trace("t2".to_string());
        session.record_entry("world".to_string(), "t2".to_string());
        let snap = SnapshotEngine::generate_session_snapshot(
            sessions.current_session().unwrap(),
        );
        assert_eq!(snap.command_count, 2);
        assert_eq!(snap.trace_count, 2);
        assert_eq!(snap.last_trace_id, "t2");
        assert_eq!(snap.last_input, "world");
    }

    #[test]
    fn test_engine_generate_system_snapshot_trace_count() {
        let engine = SnapshotEngine::new();
        let mut runtime = PlatformRuntime::new();
        let sessions = SessionManager::new();
        runtime.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        assert_eq!(snap.trace_count, 1);
    }

    #[test]
    fn test_engine_execution_snapshot_from_output() {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let snap = SnapshotEngine::generate_execution_snapshot(&result.output);
        assert_eq!(snap.trace_id, result.trace_id);
        assert!(!snap.raw_input.is_empty());
        assert!(snap.stage_count > 0);
    }

    #[test]
    fn test_engine_trace_snapshot_from_trace() {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let snap = SnapshotEngine::generate_trace_snapshot(trace);
        assert_eq!(snap.trace_id, result.trace_id);
        assert_eq!(snap.stages.len(), 7);
    }

    #[test]
    fn test_engine_determinism_100_system_snapshots() {
        let engine_a = SnapshotEngine::new();
        let mut runtime_a = PlatformRuntime::new();
        let sessions_a = SessionManager::new();
        let result_a = runtime_a.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let snap_a = engine_a.generate_system_snapshot(&runtime_a, &sessions_a, Some(&result_a.output));

        for _ in 0..100 {
            let engine_b = SnapshotEngine::new();
            let mut runtime_b = PlatformRuntime::new();
            let sessions_b = SessionManager::new();
            let result_b = runtime_b.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
            let snap_b = engine_b.generate_system_snapshot(&runtime_b, &sessions_b, Some(&result_b.output));
            assert_eq!(snap_b.trace_count, snap_a.trace_count);
            assert_eq!(snap_b.session_count, snap_a.session_count);
        }
    }
}
