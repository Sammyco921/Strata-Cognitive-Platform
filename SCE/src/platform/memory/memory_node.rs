use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryType {
    Observation,
    Interaction,
    ExecutionResult,
    PlanOutcome,
    SystemStateSnapshot,
}

impl MemoryType {
    pub fn label(&self) -> &'static str {
        match self {
            MemoryType::Observation => "observation",
            MemoryType::Interaction => "interaction",
            MemoryType::ExecutionResult => "execution_result",
            MemoryType::PlanOutcome => "plan_outcome",
            MemoryType::SystemStateSnapshot => "state_snapshot",
        }
    }

    pub fn all() -> Vec<MemoryType> {
        vec![
            MemoryType::Observation,
            MemoryType::Interaction,
            MemoryType::ExecutionResult,
            MemoryType::PlanOutcome,
            MemoryType::SystemStateSnapshot,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryNode {
    pub node_id: String,
    pub content: String,
    pub memory_type: MemoryType,
    pub importance_score: f64,
    pub timestamp_sequence: u64,
    pub links: Vec<String>,
}
