//! # Memory Store — Phase I
//!
//! Build a derived memory model from event history.
//!
//! NO persistence of new truth. Only reconstruction.
//!
//! ## Strict Rules
//!
//! - ONLY read ControlEventStream
//! - NO mutation
//! - NO execution
//! - NO external IO
//! - MUST be deterministic (same events → same snapshot)

use crate::agent::task_tracker::{infer_task_id, update_task_state};
use crate::platform::control::event::ControlEvent;
use crate::platform::control::intent::ControlIntent;
use std::collections::BTreeMap;

/// Status of a tracked task.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskStatus {
    /// All steps completed successfully.
    Completed,
    /// Task is incomplete — some steps unresolved.
    InProgress,
    /// Task failed or was denied.
    Failed,
    /// Task was explicitly stopped before completion.
    Interrupted,
}

/// A pending intent that has not yet been executed.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingIntent {
    pub intent: ControlIntent,
    pub reason: String,
}

/// An intent that was executed and has a recorded outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutedIntent {
    pub intent: ControlIntent,
    pub event_id: String,
    pub sequence: u64,
    pub success: bool,
    pub output: String,
}

/// Persistent memory for a single task.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskMemory {
    pub task_id: String,
    pub goal: String,
    pub last_status: TaskStatus,
    pub last_execution_time: u64,
    pub unresolved_steps: Vec<PendingIntent>,
    pub completed_steps: Vec<ExecutedIntent>,
}

/// A repeated failure pattern detected across events.
#[derive(Debug, Clone, PartialEq)]
pub struct FailurePattern {
    pub pattern_id: String,
    pub description: String,
    pub affected_task_ids: Vec<String>,
    pub event_ids: Vec<String>,
    pub frequency: usize,
}

/// A snapshot of all task memory derived from the event stream.
#[derive(Debug, Clone, PartialEq)]
pub struct MemorySnapshot {
    pub active_tasks: Vec<TaskMemory>,
    pub recent_tasks: Vec<TaskMemory>,
    pub failure_clusters: Vec<FailurePattern>,
}

/// Build a complete memory snapshot from an event slice.
///
/// Deterministic: same events in same order → identical snapshot.
pub fn build_memory_snapshot(events: &[ControlEvent]) -> MemorySnapshot {
    if events.is_empty() {
        return MemorySnapshot {
            active_tasks: vec![],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
    }

    // Group events by task ID
    let mut task_events: BTreeMap<String, Vec<&ControlEvent>> = BTreeMap::new();
    for event in events {
        let task_id = infer_task_id(&event.intent);
        task_events.entry(task_id).or_default().push(event);
    }

    // Build task memory for each group
    let mut all_tasks: Vec<TaskMemory> = Vec::new();
    for (task_id, group) in &task_events {
        let mut task = TaskMemory {
            task_id: task_id.clone(),
            goal: group.first().map_or_else(|| "unknown".into(), |e| describe_intent(&e.intent)),
            last_status: TaskStatus::InProgress,
            last_execution_time: 0,
            unresolved_steps: vec![],
            completed_steps: vec![],
        };

        for event in group {
            update_task_state(&mut task, event);
            if event.timestamp_sequence > task.last_execution_time {
                task.last_execution_time = event.timestamp_sequence;
            }
        }

        all_tasks.push(task);
    }

    // Finalize task statuses:
    // InProgress with no unresolved steps and at least one completed step → Completed
    for task in &mut all_tasks {
        if task.last_status == TaskStatus::InProgress
            && task.unresolved_steps.is_empty()
            && !task.completed_steps.is_empty()
        {
            task.last_status = TaskStatus::Completed;
        }
    }

    // Sort by last execution time (most recent first)
    all_tasks.sort_by(|a, b| b.last_execution_time.cmp(&a.last_execution_time));

    // Split into active (in-progress + failed) and recent (completed)
    let mut active: Vec<TaskMemory> = Vec::new();
    let mut recent: Vec<TaskMemory> = Vec::new();
    for task in all_tasks {
        match task.last_status {
            TaskStatus::Completed | TaskStatus::Interrupted => {
                recent.push(task);
            }
            TaskStatus::InProgress | TaskStatus::Failed => {
                active.push(task);
            }
        }
    }

    let failure_clusters = cluster_failures(events);

    MemorySnapshot {
        active_tasks: active,
        recent_tasks: recent,
        failure_clusters,
    }
}

/// Reconstruct the memory for a specific task from the event stream.
pub fn reconstruct_task_memory(task_id: &str, events: &[ControlEvent]) -> Option<TaskMemory> {
    let snapshot = build_memory_snapshot(events);
    snapshot
        .active_tasks
        .into_iter()
        .chain(snapshot.recent_tasks)
        .find(|t| t.task_id == task_id)
}

/// Cluster failures by intent tag and capability ID.
///
/// Groups repeated failures of the same intent type into patterns.
pub fn cluster_failures(events: &[ControlEvent]) -> Vec<FailurePattern> {
    let failed_events: Vec<&ControlEvent> = events
        .iter()
        .filter(|e| matches!(e.outcome.classification_key(), "failed" | "denied"))
        .collect();

    if failed_events.is_empty() {
        return vec![];
    }

    // Group by intent tag
    let mut by_tag: BTreeMap<String, Vec<&ControlEvent>> = BTreeMap::new();
    for event in &failed_events {
        let tag = crate::platform::capability::IntentTag::from_intent(&event.intent).0;
        by_tag.entry(tag).or_default().push(event);
    }

    let mut patterns: Vec<FailurePattern> = Vec::new();
    for (tag, group) in &by_tag {
        let task_ids: Vec<String> = group
            .iter()
            .map(|e| infer_task_id(&e.intent))
            .collect();
        let event_ids: Vec<String> = group.iter().map(|e| e.id.clone()).collect();
        patterns.push(FailurePattern {
            pattern_id: format!("fail_{}", tag),
            description: format!("{} failed {} time(s)", tag, group.len()),
            affected_task_ids: task_ids,
            event_ids,
            frequency: group.len(),
        });
    }

    patterns.sort_by(|a, b| b.frequency.cmp(&a.frequency));
    patterns
}

/// Produce a human-readable description of an intent.
fn describe_intent(intent: &ControlIntent) -> String {
    let tag = crate::platform::capability::IntentTag::from_intent(intent).0;
    format!("{}", tag).chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::event::*;
    use crate::platform::control::ControlSource;
    use crate::platform::control::DenialReason;

    fn make_event(
        id: &str,
        intent: ControlIntent,
        seq: u64,
        outcome: ControlOutcome,
    ) -> ControlEvent {
        ControlEvent {
            id: id.into(),
            timestamp_sequence: seq,
            source: ControlSource::Api,
            intent,
            execution_mode: crate::platform::control::mode::ExecutionMode::Controlled,
            resolved_action: String::new(),
            permission_state: crate::platform::control::permission::PermissionState::Granted {
                permission_id: "test".into(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace: PhaseTrace::empty(),
            tool_calls: vec![],
            outcome,
            execution_state_summary: None,
            user_id: String::new(),
            session_id: String::new(),
        }
    }

    #[test]
    fn test_empty_events_returns_empty_snapshot() {
        let snapshot = build_memory_snapshot(&[]);
        assert!(snapshot.active_tasks.is_empty());
        assert!(snapshot.recent_tasks.is_empty());
        assert!(snapshot.failure_clusters.is_empty());
    }

    #[test]
    fn test_single_completed_event() {
        let events = vec![make_event(
            "e1",
            ControlIntent::GetCPUUsage,
            1,
            ControlOutcome::Completed {
                output: "cpu: 50%".into(),
            },
        )];
        let snapshot = build_memory_snapshot(&events);
        assert!(snapshot.active_tasks.is_empty());
        assert_eq!(snapshot.recent_tasks.len(), 1);
        assert_eq!(snapshot.recent_tasks[0].completed_steps.len(), 1);
    }

    #[test]
    fn test_failed_event_task_active() {
        let events = vec![make_event(
            "e1",
            ControlIntent::GetDiskHealth,
            1,
            ControlOutcome::Failed {
                error: crate::platform::control::error::ExecutionError::TaskGraphExecutionError {
                    reason: "disk check failed".into(),
                },
            },
        )];
        let snapshot = build_memory_snapshot(&events);
        assert_eq!(snapshot.active_tasks.len(), 1);
        assert_eq!(snapshot.active_tasks[0].last_status, TaskStatus::Failed);
    }

    #[test]
    fn test_denied_event_task_active() {
        let events = vec![make_event(
            "e1",
            ControlIntent::FileWrite {
                path: "/tmp/test.txt".into(),
                content: "data".into(),
            },
            1,
            ControlOutcome::Denied {
                reason: DenialReason::PermissionNotGranted("test".into()),
            },
        )];
        let snapshot = build_memory_snapshot(&events);
        assert_eq!(snapshot.active_tasks.len(), 1);
    }

    #[test]
    fn test_multiple_events_grouped_by_task() {
        let events = vec![
            make_event("e1", ControlIntent::GetCPUUsage, 1, ControlOutcome::Completed { output: "ok".into() }),
            make_event("e2", ControlIntent::GetMemoryPressure, 2, ControlOutcome::Completed { output: "ok".into() }),
        ];
        let snapshot = build_memory_snapshot(&events);
        // Different intents → different task IDs
        assert_eq!(snapshot.recent_tasks.len(), 2);
    }

    #[test]
    fn test_reconstruct_task_memory() {
        let events = vec![make_event(
            "e1",
            ControlIntent::GetCPUUsage,
            1,
            ControlOutcome::Completed { output: "cpu: 50%".into() },
        )];
        let task_id = infer_task_id(&ControlIntent::GetCPUUsage);
        let task = reconstruct_task_memory(&task_id, &events);
        assert!(task.is_some());
        assert_eq!(task.unwrap().task_id, task_id);
    }

    #[test]
    fn test_cluster_failures() {
        let events = vec![
            make_event("e1", ControlIntent::GetDiskHealth, 1, ControlOutcome::Failed {
                error: crate::platform::control::error::ExecutionError::TaskGraphExecutionError {
                    reason: "fail".into(),
                },
            }),
            make_event("e2", ControlIntent::GetDiskHealth, 2, ControlOutcome::Failed {
                error: crate::platform::control::error::ExecutionError::TaskGraphExecutionError {
                    reason: "fail".into(),
                },
            }),
        ];
        let patterns = cluster_failures(&events);
        assert_eq!(patterns.len(), 1);
        assert_eq!(patterns[0].frequency, 2);
    }

    #[test]
    fn test_no_failures_no_clusters() {
        let events = vec![make_event(
            "e1",
            ControlIntent::GetCPUUsage,
            1,
            ControlOutcome::Completed { output: "ok".into() },
        )];
        let patterns = cluster_failures(&events);
        assert!(patterns.is_empty());
    }

    #[test]
    fn test_deterministic_snapshot() {
        let events = vec![
            make_event("e1", ControlIntent::GetCPUUsage, 1, ControlOutcome::Completed { output: "a".into() }),
            make_event("e2", ControlIntent::GetMemoryPressure, 2, ControlOutcome::Completed { output: "b".into() }),
        ];
        let first = build_memory_snapshot(&events);
        for _ in 0..100 {
            let result = build_memory_snapshot(&events);
            assert_eq!(result.active_tasks.len(), first.active_tasks.len());
            assert_eq!(result.recent_tasks.len(), first.recent_tasks.len());
        }
    }
}
