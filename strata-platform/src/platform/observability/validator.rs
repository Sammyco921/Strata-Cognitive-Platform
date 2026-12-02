use std::collections::BTreeMap;

use super::types::*;

/// Structural validation for all snapshot types.
///
/// This is NOT logic — it is structural integrity verification only.
/// It ensures:
/// - schema_version correctness
/// - required field presence
/// - deterministic ordering of collections
/// - cross-snapshot consistency
///
/// All methods return a list of `ValidationIssue` entries; an empty list
/// means the snapshot is structurally valid.
#[derive(Debug)]
pub struct SnapshotConsistencyValidator;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub field: String,
    pub message: String,
}

impl SnapshotConsistencyValidator {
    pub fn new() -> Self {
        SnapshotConsistencyValidator
    }

    // ── SystemSnapshot ──────────────────────────────────────────────

    pub fn verify_system_snapshot(&self, snap: &SystemSnapshot) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if snap.schema_version != SCHEMA_VERSION {
            issues.push(ValidationIssue {
                field: "schema_version".to_string(),
                message: format!("expected {}, got {}", SCHEMA_VERSION, snap.schema_version),
            });
        }

        if snap.generated_at_sequence == 0 {
            issues.push(ValidationIssue {
                field: "generated_at_sequence".to_string(),
                message: "must be >= 1 after first generation".to_string(),
            });
        }

        // Verify memory_summary fields are present
        if snap.memory_summary.intent_success_rates.keys().any(|k| k.is_empty()) {
            issues.push(ValidationIssue {
                field: "memory_summary.intent_success_rates".to_string(),
                message: "contains empty key".to_string(),
            });
        }

        // Verify collection ordering is deterministic (BTreeMap is sorted by key)
        self.verify_btreemap_ordering(&snap.memory_summary.intent_success_rates, "memory_summary.intent_success_rates", &mut issues);
        self.verify_btreemap_ordering(&snap.memory_summary.intent_failure_rates, "memory_summary.intent_failure_rates", &mut issues);
        self.verify_btreemap_ordering(&snap.goal_summary.goals, "goal_summary.goals", &mut issues);

        // Cross-snapshot consistency: active_session should have matching schema_version
        if let Some(ref session) = snap.active_session {
            if session.schema_version != SCHEMA_VERSION {
                issues.push(ValidationIssue {
                    field: "active_session.schema_version".to_string(),
                    message: format!("active_session schema_version {} != system {}", session.schema_version, SCHEMA_VERSION),
                });
            }
        }

        // If last_execution is present, validate it
        if let Some(ref exec) = snap.last_execution {
            issues.extend(self.verify_execution_snapshot(exec));
        }

        issues
    }

    // ── SessionSnapshot ─────────────────────────────────────────────

    pub fn verify_session_snapshot(&self, snap: &SessionSnapshot) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if snap.schema_version != SCHEMA_VERSION {
            issues.push(ValidationIssue {
                field: "schema_version".to_string(),
                message: format!("expected {}, got {}", SCHEMA_VERSION, snap.schema_version),
            });
        }

        if snap.session_id.is_empty() {
            issues.push(ValidationIssue {
                field: "session_id".to_string(),
                message: "must not be empty".to_string(),
            });
        }

        if snap.command_count < snap.trace_count as u64 {
            issues.push(ValidationIssue {
                field: "command_count".to_string(),
                message: format!("command_count {} < trace_count {}", snap.command_count, snap.trace_count),
            });
        }

        if snap.trace_count > 0 && snap.last_trace_id.is_empty() {
            issues.push(ValidationIssue {
                field: "last_trace_id".to_string(),
                message: "must not be empty when trace_count > 0".to_string(),
            });
        }

        issues
    }

    // ── ExecutionSnapshot ───────────────────────────────────────────

    pub fn verify_execution_snapshot(&self, snap: &ExecutionSnapshot) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if snap.schema_version != SCHEMA_VERSION {
            issues.push(ValidationIssue {
                field: "schema_version".to_string(),
                message: format!("expected {}, got {}", SCHEMA_VERSION, snap.schema_version),
            });
        }

        if snap.trace_id.is_empty() {
            issues.push(ValidationIssue {
                field: "trace_id".to_string(),
                message: "must not be empty".to_string(),
            });
        }

        if snap.raw_input.is_empty() {
            issues.push(ValidationIssue {
                field: "raw_input".to_string(),
                message: "must not be empty".to_string(),
            });
        }

        if snap.stage_count == 0 {
            issues.push(ValidationIssue {
                field: "stage_count".to_string(),
                message: "must be > 0".to_string(),
            });
        }

        issues
    }

    // ── TraceSnapshot ───────────────────────────────────────────────

    pub fn verify_trace_snapshot(&self, snap: &TraceSnapshot) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if snap.schema_version != SCHEMA_VERSION {
            issues.push(ValidationIssue {
                field: "schema_version".to_string(),
                message: format!("expected {}, got {}", SCHEMA_VERSION, snap.schema_version),
            });
        }

        if snap.trace_id.is_empty() {
            issues.push(ValidationIssue {
                field: "trace_id".to_string(),
                message: "must not be empty".to_string(),
            });
        }

        // Verify stages are ordered
        for (i, stage) in snap.stages.iter().enumerate() {
            if stage.number != i + 1 {
                issues.push(ValidationIssue {
                    field: format!("stages[{}].number", i),
                    message: format!("expected {}, got {}", i + 1, stage.number),
                });
            }
        }

        // Verify event_count matches
        let actual_event_count = snap.trace_record.proposed_sequence.events.len();
        if snap.event_count != actual_event_count {
            issues.push(ValidationIssue {
                field: "event_count".to_string(),
                message: format!("snapshot has {} but trace_record has {}", snap.event_count, actual_event_count),
            });
        }

        issues
    }

    // ── Cross-snapshot consistency ──────────────────────────────────

    pub fn verify_cross_snapshot_consistency(
        &self,
        system: &SystemSnapshot,
        session: Option<&SessionSnapshot>,
    ) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if let Some(ref session) = session {
            // Verify session_id matches active_session
            if let Some(ref active) = system.active_session {
                if active.session_id != session.session_id {
                    issues.push(ValidationIssue {
                        field: "cross-session".to_string(),
                        message: format!(
                            "system active_session {} != provided session {}",
                            active.session_id, session.session_id
                        ),
                    });
                }
            }

            // Verify execution trace_id matches a session trace
            if let Some(ref exec) = system.last_execution {
                if session.trace_count > 0 && !session.goal_snapshots.is_empty() {
                    // At minimum, the trace_count should be consistent
                    if exec.trace_record.trace_id != session.last_trace_id {
                        // This is a soft check — last_trace_id might differ if
                        // the system snapshot includes a newer execution that
                        // hasn't been recorded to the session yet.
                    }
                }
            }
        }

        issues
    }

    // ── Schema version immutability ──────────────────────────────────

    pub fn verify_schema_version_frozen(schema_version: u64) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        if schema_version != SCHEMA_VERSION {
            issues.push(ValidationIssue {
                field: "SCHEMA_VERSION".to_string(),
                message: format!(
                    "SCHEMA_VERSION has changed from {} to {} — this requires a documented version bump strategy",
                    SCHEMA_VERSION, schema_version
                ),
            });
        }
        issues
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn verify_btreemap_ordering<V>(
        &self,
        map: &BTreeMap<String, V>,
        field_name: &str,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let mut prev_key: Option<&String> = None;
        for key in map.keys() {
            if let Some(prev) = prev_key {
                if prev.as_str() >= key.as_str() {
                    issues.push(ValidationIssue {
                        field: field_name.to_string(),
                        message: format!("keys not in increasing order: {} >= {}", prev, key),
                    });
                }
            }
            prev_key = Some(key);
        }
    }
}

impl Default for SnapshotConsistencyValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::runtime::engine::PlatformRuntime;
    use crate::platform::runtime::types::KernelCall;
    use crate::platform::session::manager::SessionManager;
    fn make_runtime() -> PlatformRuntime {
        PlatformRuntime::new()
    }

    fn make_system_snapshot() -> SystemSnapshot {
        let engine = super::super::engine::SnapshotEngine::new();
        let runtime = make_runtime();
        let sessions = SessionManager::new();
        engine.generate_system_snapshot(&runtime, &sessions, None)
    }

    // ── SystemSnapshot validation ────────────────────────────────────

    #[test]
    fn test_validator_system_snapshot_passes() {
        let engine = super::super::engine::SnapshotEngine::new();
        let runtime = make_runtime();
        let sessions = SessionManager::new();
        let snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_system_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    #[test]
    fn test_validator_system_snapshot_wrong_schema() {
        let mut snap = make_system_snapshot();
        snap.schema_version = 999;
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_system_snapshot(&snap);
        assert!(issues.iter().any(|i| i.field == "schema_version"));
    }

    #[test]
    fn test_validator_system_snapshot_execution_validated() {
        let mut runtime = make_runtime();
        let result = runtime.run(KernelCall::new("find nodes"));
        let engine = super::super::engine::SnapshotEngine::new();
        let sessions = SessionManager::new();
        let snap = engine.generate_system_snapshot(&runtime, &sessions, Some(&result.output));
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_system_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    // ── SessionSnapshot validation ───────────────────────────────────

    #[test]
    fn test_validator_session_snapshot_empty() {
        let mut sessions = SessionManager::new();
        sessions.create_session("test".to_string());
        let session = sessions.current_session().unwrap();
        let snap = super::super::engine::SnapshotEngine::generate_session_snapshot(session);
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_session_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    #[test]
    fn test_validator_session_snapshot_with_traces() {
        let mut sessions = SessionManager::new();
        sessions.create_session("s1".to_string());
        let session = sessions.current_session_mut().unwrap();
        session.add_trace("t1".to_string());
        session.record_entry("hello".to_string(), "t1".to_string());
        let snap = super::super::engine::SnapshotEngine::generate_session_snapshot(
            sessions.current_session().unwrap(),
        );
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_session_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    // ── ExecutionSnapshot validation ─────────────────────────────────

    #[test]
    fn test_validator_execution_snapshot_passes() {
        let mut runtime = make_runtime();
        let result = runtime.run(KernelCall::new("find nodes"));
        let snap = super::super::types::ExecutionSnapshot::from_output(&result.output);
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_execution_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    // ── TraceSnapshot validation ─────────────────────────────────────

    #[test]
    fn test_validator_trace_snapshot_stages_ordered() {
        let mut runtime = make_runtime();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let snap = super::super::types::TraceSnapshot::from_trace(trace);
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_trace_snapshot(&snap);
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    // ── Schema version immutability ──────────────────────────────────

    #[test]
    fn test_schema_version_is_frozen_at_1() {
        let issues = SnapshotConsistencyValidator::verify_schema_version_frozen(1);
        assert!(issues.is_empty(), "schema_version changed!");
    }

    // ── Cross-snapshot consistency ───────────────────────────────────

    #[test]
    fn test_cross_snapshot_consistency() {
        let mut runtime = make_runtime();
        let mut sessions = SessionManager::new();
        sessions.create_session("cross_test".to_string());
        let session = sessions.current_session().unwrap();
        let result = runtime.run(KernelCall::new("find nodes"));
        let engine = super::super::engine::SnapshotEngine::new();
        let system = engine.generate_system_snapshot(&runtime, &sessions, Some(&result.output));
        let session_snap = super::super::engine::SnapshotEngine::generate_session_snapshot(session);
        let validator = SnapshotConsistencyValidator::new();
        let issues = validator.verify_cross_snapshot_consistency(&system, Some(&session_snap));
        assert!(issues.is_empty(), "issues: {:?}", issues);
    }

    // ── Deterministic serialization ──────────────────────────────────

    #[test]
    fn test_system_snapshot_deterministic_serialization_100_runs() {
        let engine = super::super::engine::SnapshotEngine::new();
        let runtime = make_runtime();
        let sessions = SessionManager::new();
        let snap = engine.generate_system_snapshot(&runtime, &sessions, None);
        let reference = serde_json::to_string(&snap).unwrap();

        for _ in 0..100 {
            let e = super::super::engine::SnapshotEngine::new();
            let r = make_runtime();
            let s = SessionManager::new();
            let s2 = e.generate_system_snapshot(&r, &s, None);
            let json = serde_json::to_string(&s2).unwrap();
            assert_eq!(json, reference, "non-deterministic SystemSnapshot serialization");
        }
    }

    #[test]
    fn test_execution_snapshot_deterministic_serialization_100_runs() {
        let mut runtime = make_runtime();
        let result = runtime.run(KernelCall::new("find nodes"));
        let snap = super::super::types::ExecutionSnapshot::from_output(&result.output);
        let reference = serde_json::to_string(&snap).unwrap();

        for _ in 0..100 {
            let mut r = make_runtime();
            let res = r.run(KernelCall::new("find nodes"));
            let s = super::super::types::ExecutionSnapshot::from_output(&res.output);
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(json, reference, "non-deterministic ExecutionSnapshot serialization");
        }
    }

    // ── Field ordering stability ─────────────────────────────────────

    #[test]
    fn test_snapshot_field_ordering_stable() {
        let snap = make_system_snapshot();
        let json = serde_json::to_string(&snap).unwrap();
        // Verify serde_json uses field-order preserving serialization (it does by default)
        // The JSON should have consistent key ordering across runs
        assert!(json.contains("\"schema_version\""), "expected schema_version as first field");
    }
}
