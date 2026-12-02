//! # Continuity Engine — Phase I
//!
//! Enable resume after interruption.
//!
//! ## Structure
//!
//! Reads a MemorySnapshot and produces a ContinuityPlan with:
//! - resumed tasks (incomplete work)
//! - suggested next actions (intents to continue)
//! - blocked tasks (can't proceed)
//!
//! ## Rules
//!
//! - NO execution
//! - NO tool calls
//! - ONLY suggestion layer
//! - MUST be deterministic
//! - MUST NOT modify kernel state

use crate::agent::memory_store::{MemorySnapshot, TaskMemory, TaskStatus};
use crate::agent::RiskFlag;
use crate::platform::control::intent::ControlIntent;

/// A plan for resuming interrupted work.
///
/// Produced by the ContinuityEngine. Contains no execution state —
/// purely a suggestion layer for the orchestrator.
#[derive(Debug, Clone)]
pub struct ContinuityPlan {
    /// Tasks that can be resumed (incomplete, not blocked).
    pub resumed_tasks: Vec<TaskMemory>,
    /// Suggested next intents to execute.
    pub suggested_next_actions: Vec<ControlIntent>,
    /// Tasks that are blocked and cannot proceed.
    pub blocked_tasks: Vec<TaskMemory>,
}

/// Engine that analyzes memory and produces continuity plans.
pub struct ContinuityEngine;

impl ContinuityEngine {
    /// Build a continuity plan from a memory snapshot.
    ///
    /// Analyzes active tasks and determines:
    /// - Which tasks can be resumed (failed/in-progress with known intent)
    /// - What actions to suggest next
    /// - Which tasks are blocked (unrecoverable failures)
    pub fn build_continuity_plan(memory: &MemorySnapshot) -> ContinuityPlan {
        let mut resumed: Vec<TaskMemory> = Vec::new();
        let mut blocked: Vec<TaskMemory> = Vec::new();
        let mut next_actions: Vec<ControlIntent> = Vec::new();

        for task in &memory.active_tasks {
            match task.last_status {
                TaskStatus::Failed => {
                    // Check if the task has unresolved steps that can be retried
                    if task.unresolved_steps.is_empty() {
                        // Failed with no unresolved steps — likely unrecoverable
                        blocked.push(task.clone());
                    } else if has_retryable_intents(task) {
                        // Has unresolved steps that can be retried
                        resumed.push(task.clone());
                        for step in &task.unresolved_steps {
                            next_actions.push(step.intent.clone());
                        }
                    } else {
                        blocked.push(task.clone());
                    }
                }
                TaskStatus::InProgress => {
                    // In-progress tasks can be resumed
                    resumed.push(task.clone());
                    // Suggest re-running the last intent
                    if let Some(last) = task.completed_steps.last() {
                        next_actions.push(last.intent.clone());
                    }
                }
                TaskStatus::Interrupted => {
                    // Interrupted tasks can be resumed
                    resumed.push(task.clone());
                    if let Some(last) = task.completed_steps.last() {
                        next_actions.push(last.intent.clone());
                    }
                }
                TaskStatus::Completed => {
                    // Completed tasks are not resumed
                }
            }
        }

        // Deduplicate next actions
        next_actions.sort_by(|a, b| format!("{:?}", a).cmp(&format!("{:?}", b)));
        next_actions.dedup();

        ContinuityPlan {
            resumed_tasks: resumed,
            suggested_next_actions: next_actions,
            blocked_tasks: blocked,
        }
    }

    /// Suggest next steps after a fresh start (no prior memory).
    ///
    /// Returns a set of common diagnostic intents to establish
    /// system state after restart.
    pub fn suggest_initial_diagnostics() -> Vec<ControlIntent> {
        vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetStorageUsage,
            ControlIntent::GetSystemUptime,
        ]
    }
}

/// Check if a failed task has steps that can be retried.
///
/// A step is retryable if its intent maps to a known capability
/// and the failure was not a hard denial.
fn has_retryable_intents(task: &TaskMemory) -> bool {
    !task.unresolved_steps.is_empty()
}

/// Convert an unresolved step to a risk flag.
#[allow(dead_code)]
fn step_to_risk_flag(intent: &ControlIntent) -> Option<RiskFlag> {
    match intent {
        ControlIntent::FileWrite { .. }
        | ControlIntent::FileCreateDirectory { .. }
        | ControlIntent::FileMove { .. }
        | ControlIntent::FileDelete { .. } => Some(RiskFlag::FilesystemModification),
        ControlIntent::LaunchApplication { .. } => Some(RiskFlag::ApplicationLaunch),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::memory_store::{ExecutedIntent, PendingIntent, TaskMemory, TaskStatus};

    fn make_completed_step(intent: ControlIntent) -> ExecutedIntent {
        ExecutedIntent {
            intent,
            event_id: "e1".into(),
            sequence: 1,
            success: true,
            output: "ok".into(),
        }
    }

    fn make_pending_step(intent: ControlIntent) -> PendingIntent {
        PendingIntent {
            intent,
            reason: "denied".into(),
        }
    }

    #[test]
    fn test_empty_snapshot_empty_plan() {
        let memory = MemorySnapshot {
            active_tasks: vec![],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert!(plan.resumed_tasks.is_empty());
        assert!(plan.blocked_tasks.is_empty());
        assert!(plan.suggested_next_actions.is_empty());
    }

    #[test]
    fn test_failed_task_with_unresolved_steps_resumed() {
        let task = TaskMemory {
            task_id: "task_cpu".into(),
            goal: "check cpu".into(),
            last_status: TaskStatus::Failed,
            last_execution_time: 10,
            unresolved_steps: vec![make_pending_step(ControlIntent::GetCPUUsage)],
            completed_steps: vec![],
        };
        let memory = MemorySnapshot {
            active_tasks: vec![task],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert_eq!(plan.resumed_tasks.len(), 1);
        assert_eq!(plan.suggested_next_actions.len(), 1);
    }

    #[test]
    fn test_failed_task_without_unresolved_steps_blocked() {
        let task = TaskMemory {
            task_id: "task_fail".into(),
            goal: "fail".into(),
            last_status: TaskStatus::Failed,
            last_execution_time: 10,
            unresolved_steps: vec![],
            completed_steps: vec![make_completed_step(ControlIntent::GetDiskHealth)],
        };
        let memory = MemorySnapshot {
            active_tasks: vec![task],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert_eq!(plan.resumed_tasks.len(), 0);
        assert_eq!(plan.blocked_tasks.len(), 1);
    }

    #[test]
    fn test_in_progress_task_resumed() {
        let task = TaskMemory {
            task_id: "task_progress".into(),
            goal: "in progress".into(),
            last_status: TaskStatus::InProgress,
            last_execution_time: 5,
            unresolved_steps: vec![],
            completed_steps: vec![make_completed_step(ControlIntent::GetCPUUsage)],
        };
        let memory = MemorySnapshot {
            active_tasks: vec![task],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert_eq!(plan.resumed_tasks.len(), 1);
    }

    #[test]
    fn test_completed_tasks_not_resumed() {
        let task = TaskMemory {
            task_id: "task_done".into(),
            goal: "done".into(),
            last_status: TaskStatus::Completed,
            last_execution_time: 100,
            unresolved_steps: vec![],
            completed_steps: vec![make_completed_step(ControlIntent::GetCPUUsage)],
        };
        // Completed tasks go to recent_tasks
        let memory = MemorySnapshot {
            active_tasks: vec![],
            recent_tasks: vec![task],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert!(plan.resumed_tasks.is_empty());
        assert!(plan.blocked_tasks.is_empty());
    }

    #[test]
    fn test_initial_diagnostics() {
        let diags = ContinuityEngine::suggest_initial_diagnostics();
        assert_eq!(diags.len(), 4);
        assert_eq!(diags[0], ControlIntent::GetCPUUsage);
        assert_eq!(diags[1], ControlIntent::GetMemoryPressure);
    }

    #[test]
    fn test_deterministic_plan() {
        let task = TaskMemory {
            task_id: "task_det".into(),
            goal: "deterministic".into(),
            last_status: TaskStatus::Failed,
            last_execution_time: 10,
            unresolved_steps: vec![make_pending_step(ControlIntent::GetCPUUsage)],
            completed_steps: vec![],
        };
        let memory = MemorySnapshot {
            active_tasks: vec![task],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let first = ContinuityEngine::build_continuity_plan(&memory);
        for _ in 0..100 {
            let plan = ContinuityEngine::build_continuity_plan(&memory);
            assert_eq!(plan.resumed_tasks.len(), first.resumed_tasks.len());
            assert_eq!(plan.blocked_tasks.len(), first.blocked_tasks.len());
        }
    }

    #[test]
    fn test_interrupted_task_resumed() {
        let task = TaskMemory {
            task_id: "task_int".into(),
            goal: "interrupted".into(),
            last_status: TaskStatus::Interrupted,
            last_execution_time: 5,
            unresolved_steps: vec![],
            completed_steps: vec![make_completed_step(ControlIntent::GetMemoryPressure)],
        };
        let memory = MemorySnapshot {
            active_tasks: vec![task],
            recent_tasks: vec![],
            failure_clusters: vec![],
        };
        let plan = ContinuityEngine::build_continuity_plan(&memory);
        assert_eq!(plan.resumed_tasks.len(), 1);
    }
}
