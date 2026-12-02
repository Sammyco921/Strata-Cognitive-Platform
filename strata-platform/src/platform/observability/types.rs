use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::platform::runtime::kernel_bridge::{
    CoherenceReport, CognitionSystemOutput, ExecutionPlanResult, GoalEvaluation, GoalState,
    MemorySnapshot, PolicyDecision, PolicyEvaluationResult, ProposedEventSequence, TraceRecord,
};
use crate::platform::session::types::{GoalSnapshot, MemorySnapshotEntry, SessionStatus};

pub const SCHEMA_VERSION: u64 = 1;

// ── Summary types (lightweight, UI-friendly projections) ─────────────

/// Lightweight projection of memory state — no formatting, pure data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySummary {
    pub update_counter: u64,
    pub last_updated_trace_id: String,
    pub intent_success_rates: BTreeMap<String, f64>,
    pub intent_failure_rates: BTreeMap<String, f64>,
}

impl MemorySummary {
    pub fn from_memory_snapshot(snapshot: &MemorySnapshot) -> Self {
        MemorySummary {
            update_counter: snapshot.state.update_counter,
            last_updated_trace_id: snapshot.state.last_updated_trace_id.clone(),
            intent_success_rates: snapshot.success_rate_per_intent.iter().map(|(k, v)| (format!("{:?}", k), *v)).collect(),
            intent_failure_rates: snapshot.failure_rate_per_intent.iter().map(|(k, v)| (format!("{:?}", k), *v)).collect(),
        }
    }
}

/// Lightweight projection of goal state — pure data, no formatting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalSummary {
    pub goal_count: usize,
    pub goals: BTreeMap<String, String>,
}

impl GoalSummary {
    pub fn from_goal_state(state: &GoalState) -> Self {
        GoalSummary {
            goal_count: state.goals.len(),
            goals: state.goals.iter().map(|(id, g)| (id.0.clone(), format!("{:?}", g.status))).collect(),
        }
    }
}

/// A single execution stage in the timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageSummary {
    pub number: usize,
    pub name: String,
    pub status: String,
}

/// Summary of policy evaluation results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicySummary {
    pub total_events: usize,
    pub approved: usize,
    pub rejected: usize,
    pub modified: usize,
    pub deferred: usize,
}

impl PolicySummary {
    pub fn from_policy_result(result: &PolicyEvaluationResult) -> Self {
        PolicySummary {
            total_events: result.decisions.len(),
            approved: result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Approved).count(),
            rejected: result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Rejected).count(),
            modified: result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Modified).count(),
            deferred: result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Deferred).count(),
        }
    }
}

/// Summary of coherence check results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoherenceSummary {
    pub is_valid: bool,
    pub score: f64,
    pub violation_count: usize,
}

impl CoherenceSummary {
    pub fn from_coherence_report(report: &CoherenceReport) -> Self {
        CoherenceSummary {
            is_valid: report.is_valid,
            score: report.score.value(),
            violation_count: report.violations.len(),
        }
    }
}

// ── Primary snapshot types ───────────────────────────────────────────

/// Top-level system state observable from the platform at a point in time.
///
/// ## Contract
/// This is the **primary external interface** for the Strata Platform.
/// All UI layers, model layers, and debugging tools MUST consume this type.
/// - schema_version = 1 (frozen for v1 platform line)
/// - generated_at_sequence is the only non-deterministic field
/// - All collections use BTreeMap/BTreeSet for deterministic ordering
/// - NEVER add Display or formatting logic to this type
///
/// ## External Consumption
/// This snapshot is the ONLY supported external interface contract for
/// consuming system-level platform state. Future browser UI, model layers,
/// and debugging tools should parse this type via serde. Do NOT depend on
/// internal kernel types directly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub schema_version: u64,
    pub generated_at_sequence: u64,
    pub active_session: Option<SessionSnapshot>,
    pub session_count: usize,
    pub trace_count: usize,
    pub memory_summary: MemorySummary,
    pub goal_summary: GoalSummary,
    /// Full execution detail if a run has occurred — optional for lightweight queries.
    pub last_execution: Option<ExecutionSnapshot>,
}

/// Snapshot of a single session — independent of any presentation layer.
///
/// ## Contract
/// This is a stable external interface type for the Strata Platform.
/// - schema_version = 1 (frozen for v1 platform line)
/// - Contains full goal and memory histories for the session
/// - `command_count` and `trace_count` provide quick summary
/// - All vecs are in insertion order (stable, deterministic)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub schema_version: u64,
    pub session_id: String,
    pub status: SessionStatus,
    pub command_count: u64,
    pub trace_count: usize,
    pub last_trace_id: String,
    pub last_input: String,
    pub memory_snapshot: Option<MemorySnapshot>,
    pub goal_snapshot: Option<GoalState>,
    pub goal_snapshots: Vec<GoalSnapshot>,
    pub memory_snapshots: Vec<MemorySnapshotEntry>,
}

/// Snapshot of a single kernel execution — all kernel output captured as structured data.
///
/// ## Contract
/// This is a stable external interface type for the Strata Platform.
/// - schema_version = 1 (frozen for v1 platform line)
/// - Contains ALL kernel output from a single cognition pipeline run
/// - No display logic — pure data contract
/// - Fully reconstructable from serialized form
/// - Can be compared for determinism via `==` (all fields are PartialEq)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionSnapshot {
    pub schema_version: u64,
    pub trace_id: String,
    pub raw_input: String,
    pub stage_count: usize,
    pub trace_record: TraceRecord,
    pub event_sequence: ProposedEventSequence,
    pub policy_decision: PolicyDecision,
    pub policy_result: PolicyEvaluationResult,
    pub execution_result: ExecutionPlanResult,
    pub coherence_report: CoherenceReport,
    pub memory_snapshot: MemorySnapshot,
    pub goal_evaluations: Vec<GoalEvaluation>,
    pub updated_goal_state: GoalState,
}

impl ExecutionSnapshot {
    pub fn from_output(output: &CognitionSystemOutput) -> Self {
        ExecutionSnapshot {
            schema_version: SCHEMA_VERSION,
            trace_id: output.trace_record.trace_id.clone(),
            raw_input: output.trace_record.raw_input.clone(),
            stage_count: output.stage_count(),
            trace_record: output.trace_record.clone(),
            event_sequence: output.event_sequence.clone(),
            policy_decision: output.policy_decision.clone(),
            policy_result: output.policy_result.clone(),
            execution_result: output.execution_result.clone(),
            coherence_report: output.coherence_report.clone(),
            memory_snapshot: output.memory_snapshot.clone(),
            goal_evaluations: output.goal_evaluations.clone(),
            updated_goal_state: output.updated_goal_state.clone(),
        }
    }
}

/// Canonical trace representation — lightweight trace summary with full detail.
///
/// ## Contract
/// This is a stable external interface type for the Strata Platform.
/// - schema_version = 1 (frozen for v1 platform line)
/// - Stages are ordered with stable numbering
/// - Summary fields (policy, coherence, memory, goal) provide quick access
/// - Full `trace_record` is embedded for consumers that need kernel-level detail
/// - The trace MUST be reconstructable from this structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceSnapshot {
    pub schema_version: u64,
    pub trace_id: String,
    pub raw_input: String,
    pub stages: Vec<StageSummary>,
    pub event_count: usize,
    pub command_count: usize,
    pub policy_summary: PolicySummary,
    pub coherence_summary: CoherenceSummary,
    pub memory_summary: MemorySummary,
    pub goal_summary: GoalSummary,
    /// Full trace record for consumers that need kernel-level detail.
    pub trace_record: TraceRecord,
}

impl TraceSnapshot {
    pub fn from_trace(trace: &TraceRecord) -> Self {
        let stage_names = [
            "Semantic Interpretation",
            "Event Translation",
            "Policy Evaluation",
            "Execution",
            "Coherence Check",
            "Memory Update",
            "Goal Evaluation",
        ];
        let stages: Vec<StageSummary> = stage_names.iter().enumerate().map(|(i, name)| {
            StageSummary {
                number: i + 1,
                name: name.to_string(),
                status: "completed".to_string(),
            }
        }).collect();

        let _ok = trace.execution_result.results.iter().filter(|r| r.success).count();
        let _fail = trace.execution_result.results.iter().filter(|r| !r.success).count();

        TraceSnapshot {
            schema_version: SCHEMA_VERSION,
            trace_id: trace.trace_id.clone(),
            raw_input: trace.raw_input.clone(),
            stages,
            event_count: trace.proposed_sequence.events.len(),
            command_count: trace.execution_plan.commands.len(),
            policy_summary: PolicySummary {
                total_events: trace.policy_result.decisions.len(),
                approved: trace.policy_result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Approved).count(),
                rejected: trace.policy_result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Rejected).count(),
                modified: trace.policy_result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Modified).count(),
                deferred: trace.policy_result.decisions.iter().filter(|d| d.status == crate::platform::runtime::kernel_bridge::PolicyStatus::Deferred).count(),
            },
            coherence_summary: CoherenceSummary {
                is_valid: true,
                score: 1.0,
                violation_count: 0,
            },
            memory_summary: MemorySummary {
                update_counter: 0,
                last_updated_trace_id: String::new(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            trace_record: trace.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::runtime::kernel_bridge;
    use std::collections::BTreeMap;

    // ── MemorySummary ────────────────────────────────────────────────

    #[test]
    fn test_memory_summary_serialization_roundtrip() {
        let snap = MemorySummary {
            update_counter: 42,
            last_updated_trace_id: "trace_abc".to_string(),
            intent_success_rates: BTreeMap::new(),
            intent_failure_rates: BTreeMap::new(),
        };
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: MemorySummary = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.update_counter, 42);
    }

    // ── GoalSummary ──────────────────────────────────────────────────

    #[test]
    fn test_goal_summary_serialization_roundtrip() {
        let snap = GoalSummary {
            goal_count: 1,
            goals: BTreeMap::new(),
        };
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: GoalSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.goal_count, 1);
    }

    // ── PolicySummary ────────────────────────────────────────────────

    #[test]
    fn test_policy_summary_counts() {
        let summary = PolicySummary {
            total_events: 2,
            approved: 1,
            rejected: 1,
            modified: 0,
            deferred: 0,
        };
        assert_eq!(summary.total_events, 2);
        assert_eq!(summary.approved, 1);
        assert_eq!(summary.rejected, 1);
    }

    #[test]
    fn test_policy_summary_serialization_roundtrip() {
        let summary = PolicySummary {
            total_events: 3,
            approved: 2,
            rejected: 1,
            modified: 0,
            deferred: 0,
        };
        let json = serde_json::to_string(&summary).unwrap();
        let deserialized: PolicySummary = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.approved, 2);
        assert_eq!(deserialized.rejected, 1);
    }

    // ── CoherenceSummary ─────────────────────────────────────────────

    #[test]
    fn test_coherence_summary_from_report() {
        let report = kernel_bridge::CoherenceReport::new(
            "t1",
            kernel_bridge::CoherenceScore::new(0.95),
            vec![],
        );
        let summary = CoherenceSummary::from_coherence_report(&report);
        assert!(summary.is_valid);
        assert!((summary.score - 0.95).abs() < 1e-6);
        assert_eq!(summary.violation_count, 0);
    }

    #[test]
    fn test_coherence_summary_serialization_roundtrip() {
        let report = kernel_bridge::CoherenceReport::new(
            "t1",
            kernel_bridge::CoherenceScore::new(0.95),
            vec![],
        );
        let summary = CoherenceSummary::from_coherence_report(&report);
        let json = serde_json::to_string(&summary).unwrap();
        let deserialized: CoherenceSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.is_valid, summary.is_valid);
    }

    // ── TraceSnapshot ────────────────────────────────────────────────

    #[test]
    fn test_trace_snapshot_stages_ordered() {
        // Use a real trace record from the runtime.
        let mut runtime = crate::platform::runtime::engine::PlatformRuntime::new();
        let result = runtime.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let snap = TraceSnapshot::from_trace(trace);
        assert_eq!(snap.stages.len(), 7);
        for (i, stage) in snap.stages.iter().enumerate() {
            assert_eq!(stage.number, i + 1);
        }
    }

    #[test]
    fn test_trace_snapshot_serialization_roundtrip() {
        // Use a real trace record from the runtime.
        let mut runtime = crate::platform::runtime::engine::PlatformRuntime::new();
        let result = runtime.run(crate::platform::runtime::types::KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let snap = TraceSnapshot::from_trace(trace);
        let json_out = serde_json::to_string(&snap).unwrap();
        let deserialized: TraceSnapshot = serde_json::from_str(&json_out).unwrap();
        assert_eq!(deserialized.trace_id, snap.trace_id);
        assert_eq!(deserialized.schema_version, SCHEMA_VERSION);
    }

    // ── SystemSnapshot ───────────────────────────────────────────────

    #[test]
    fn test_system_snapshot_serialization_roundtrip() {
        let snap = SystemSnapshot {
            schema_version: SCHEMA_VERSION,
            generated_at_sequence: 1,
            active_session: None,
            session_count: 0,
            trace_count: 0,
            memory_summary: MemorySummary {
                update_counter: 5,
                last_updated_trace_id: "t1".to_string(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            last_execution: None,
        };
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: SystemSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.schema_version, SCHEMA_VERSION);
        assert_eq!(deserialized.generated_at_sequence, 1);
        assert!(deserialized.active_session.is_none());
    }

    // ── SessionSnapshot ──────────────────────────────────────────────

    #[test]
    fn test_session_snapshot_serialization_roundtrip() {
        let snap = SessionSnapshot {
            schema_version: SCHEMA_VERSION,
            session_id: "s1".to_string(),
            status: crate::platform::session::types::SessionStatus::Active,
            command_count: 3,
            trace_count: 3,
            last_trace_id: "t3".to_string(),
            last_input: "query".to_string(),
            memory_snapshot: None,
            goal_snapshot: None,
            goal_snapshots: vec![],
            memory_snapshots: vec![],
        };
        let json = serde_json::to_string(&snap).unwrap();
        let deserialized: SessionSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.session_id, "s1");
        assert_eq!(deserialized.command_count, 3);
    }

    // ── API purity — snapshots are pure data, no formatting ──────────

    #[test]
    fn test_snapshot_is_pure_data() {
        let snap = SystemSnapshot {
            schema_version: SCHEMA_VERSION,
            generated_at_sequence: 0,
            active_session: None,
            session_count: 0,
            trace_count: 0,
            memory_summary: MemorySummary {
                update_counter: 0,
                last_updated_trace_id: String::new(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            last_execution: None,
        };
        // Pure data — verify it serializes cleanly, no formatting logic built in.
        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.starts_with('{'));
    }
}
