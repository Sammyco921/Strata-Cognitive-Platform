//! # Task Tracker — Phase I
//!
//! Bind events to persistent task identity.
//!
//! ## Functions
//!
//! - `infer_task_id()` — derive stable task ID from ControlIntent
//! - `attach_to_existing_task()` — find existing task for an event
//! - `update_task_state()` — advance TaskMemory with a new event
//!
//! ## Rules
//!
//! - Same logical goal → same task_id
//! - Multi-step flows reuse task_id
//! - Failures remain attached to same task
//! - No splitting tasks mid-stream unless explicitly separate intent

use crate::agent::memory_store::{ExecutedIntent, PendingIntent, TaskMemory, TaskStatus};
use crate::platform::control::event::ControlEvent;
use crate::platform::control::intent::ControlIntent;

/// A stable identifier for a task derived from the intent's tag.
pub type TaskId = String;

/// Infer a deterministic task ID from a ControlIntent.
///
/// Uses IntentTag (pure enum discriminant) to produce a stable ID.
/// Same intent variant with same parameters → same task ID.
/// This ensures continuity across sessions.
pub fn infer_task_id(intent: &ControlIntent) -> TaskId {
    let tag = crate::platform::capability::IntentTag::from_intent(intent);
    let param_hash = hash_intent_params(intent);
    format!("task_{}_{}", tag.0, param_hash)
}

/// Attempt to find an existing task that matches this event.
///
/// Returns the task ID if a match is found, or generates a new one.
pub fn attach_to_existing_task(event: &ControlEvent) -> TaskId {
    // If the event has a parent, use the parent's task ID
    if let Some(ref parent_id) = event.phase_trace.parent_event_id {
        // Derive task ID from parent context — truncated hash
        let hash = simple_hash(parent_id);
        return format!("task_composite_{}", hash);
    }

    // Otherwise infer from intent
    infer_task_id(&event.intent)
}

/// Update a TaskMemory with a new ControlEvent.
///
/// Advances the task state: adds completed steps, resolves or
/// appends pending steps, updates status.
pub fn update_task_state(task: &mut TaskMemory, event: &ControlEvent) {
    let event_id = event.id.clone();
    let seq = event.timestamp_sequence;
    let intent = event.intent.clone();

    match event.outcome.classification_key() {
        "completed" => {
            let output = match &event.outcome {
                crate::platform::control::event::ControlOutcome::Completed { output } => {
                    output.clone()
                }
                _ => String::new(),
            };
            task.completed_steps.push(ExecutedIntent {
                intent: intent.clone(),
                event_id,
                sequence: seq,
                success: true,
                output,
            });
            // Remove from unresolved if present
            task.unresolved_steps.retain(|p| p.intent != intent);
            task.last_status = TaskStatus::InProgress;
        }
        "failed" => {
            task.completed_steps.push(ExecutedIntent {
                intent: intent.clone(),
                event_id,
                sequence: seq,
                success: false,
                output: String::new(),
            });
            task.last_status = TaskStatus::Failed;
        }
        "denied" => {
            let reason = match &event.outcome {
                crate::platform::control::event::ControlOutcome::Denied { reason } => {
                    format!("{:?}", reason)
                }
                _ => "denied".into(),
            };
            task.unresolved_steps.push(PendingIntent {
                intent: intent.clone(),
                reason,
            });
            task.last_status = TaskStatus::Failed;
        }
        "distributed" => {
            // Distributed events are tracked separately — mark as completed
            task.completed_steps.push(ExecutedIntent {
                intent: intent.clone(),
                event_id,
                sequence: seq,
                success: true,
                output: String::new(),
            });
            task.last_status = TaskStatus::InProgress;
        }
        _ => {}
    }
}

/// Hash intent parameters into a short hex string for task ID uniqueness.
fn hash_intent_params(intent: &ControlIntent) -> String {
    let desc = format!("{:?}", intent);
    let hash = simple_hash(&desc);
    format!("{:08x}", hash)
}

/// Simple deterministic hash for string content.
fn simple_hash(s: &str) -> u64 {
    let mut h: u64 = 5381;
    for b in s.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u64);
    }
    h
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
            execution_mode: crate::platform::control::mode::ExecutionMode::Legacy,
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
    fn test_infer_task_id_stable() {
        let id1 = infer_task_id(&ControlIntent::GetCPUUsage);
        let id2 = infer_task_id(&ControlIntent::GetCPUUsage);
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_infer_task_id_different_intents_different_ids() {
        let id1 = infer_task_id(&ControlIntent::GetCPUUsage);
        let id2 = infer_task_id(&ControlIntent::GetMemoryPressure);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_update_task_state_completed() {
        let mut task = TaskMemory {
            task_id: "test".into(),
            goal: "test".into(),
            last_status: TaskStatus::InProgress,
            last_execution_time: 0,
            unresolved_steps: vec![],
            completed_steps: vec![],
        };

        let event = make_event(
            "e1",
            ControlIntent::GetCPUUsage,
            1,
            ControlOutcome::Completed {
                output: "cpu: 50%".into(),
            },
        );

        update_task_state(&mut task, &event);
        assert_eq!(task.completed_steps.len(), 1);
        assert!(task.completed_steps[0].success);
    }

    #[test]
    fn test_update_task_state_failed() {
        let mut task = TaskMemory {
            task_id: "test".into(),
            goal: "test".into(),
            last_status: TaskStatus::InProgress,
            last_execution_time: 0,
            unresolved_steps: vec![],
            completed_steps: vec![],
        };

        let event = make_event(
            "e1",
            ControlIntent::GetDiskHealth,
            1,
            ControlOutcome::Failed {
                error: crate::platform::control::error::ExecutionError::TaskGraphExecutionError {
                    reason: "fail".into(),
                },
            },
        );

        update_task_state(&mut task, &event);
        assert_eq!(task.last_status, TaskStatus::Failed);
    }

    #[test]
    fn test_update_task_state_denied() {
        let mut task = TaskMemory {
            task_id: "test".into(),
            goal: "test".into(),
            last_status: TaskStatus::InProgress,
            last_execution_time: 0,
            unresolved_steps: vec![],
            completed_steps: vec![],
        };

        let event = make_event(
            "e1",
            ControlIntent::FileWrite {
                path: "/tmp/test.txt".into(),
                content: "data".into(),
            },
            1,
            ControlOutcome::Denied {
                reason: DenialReason::PermissionNotGranted("test".into()),
            },
        );

        update_task_state(&mut task, &event);
        assert_eq!(task.last_status, TaskStatus::Failed);
        assert_eq!(task.unresolved_steps.len(), 1);
    }

    #[test]
    fn test_attach_to_existing_task_infers_from_intent() {
        let event = make_event("e1", ControlIntent::GetCPUUsage, 1, ControlOutcome::Completed { output: "ok".into() });
        let task_id = attach_to_existing_task(&event);
        assert!(task_id.starts_with("task_"));
    }

    #[test]
    fn test_hash_deterministic() {
        let h1 = simple_hash("hello");
        let h2 = simple_hash("hello");
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_attach_with_parent_id() {
        let mut event = make_event("e1", ControlIntent::GetCPUUsage, 1, ControlOutcome::Completed { output: "ok".into() });
        event.phase_trace.parent_event_id = Some("parent_001".into());
        let task_id = attach_to_existing_task(&event);
        assert!(task_id.contains("composite"));
    }
}
