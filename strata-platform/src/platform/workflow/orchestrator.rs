use crate::platform::runtime::engine::PlatformRuntime;
use crate::platform::runtime::types::{KernelCall, KernelCallResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowStep {
    Run(String),
    RunWithMemory(String),
    RunWithTraces(String),
}

pub struct WorkflowOrchestrator;

impl WorkflowOrchestrator {
    pub fn execute_step(runtime: &mut PlatformRuntime, step: WorkflowStep) -> KernelCallResult {
        let call = match step {
            WorkflowStep::Run(input) => KernelCall::new(&input),
            WorkflowStep::RunWithMemory(input) => KernelCall::new(&input),
            WorkflowStep::RunWithTraces(input) => KernelCall::new(&input),
        };
        runtime.run(call)
    }

    pub fn execute_sequence(
        runtime: &mut PlatformRuntime,
        steps: Vec<WorkflowStep>,
    ) -> Vec<KernelCallResult> {
        steps.into_iter().map(|step| Self::execute_step(runtime, step)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_step() {
        let mut runtime = PlatformRuntime::new();
        let step = WorkflowStep::Run("find nodes".to_string());
        let result = WorkflowOrchestrator::execute_step(&mut runtime, step);
        assert_eq!(result.output.stage_count(), 12);
    }

    #[test]
    fn test_sequence_deterministic() {
        let mut runtime = PlatformRuntime::new();
        let steps = vec![
            WorkflowStep::Run("find nodes".to_string()),
            WorkflowStep::Run("describe graph".to_string()),
        ];
        let results_a = WorkflowOrchestrator::execute_sequence(&mut runtime, steps.clone());

        let mut runtime2 = PlatformRuntime::new();
        let results_b = WorkflowOrchestrator::execute_sequence(&mut runtime2, steps);

        assert_eq!(results_a.len(), results_b.len());
        for (a, b) in results_a.iter().zip(results_b.iter()) {
            assert_eq!(a.output, b.output);
        }
    }

    #[test]
    fn test_sequence_100_run_stability() {
        let mut runtime = PlatformRuntime::new();
        let steps = vec![
            WorkflowStep::Run("find nodes".to_string()),
            WorkflowStep::RunWithMemory("query graph".to_string()),
        ];
        let first = WorkflowOrchestrator::execute_sequence(&mut runtime, steps.clone());
        for _ in 0..100 {
            let mut r = PlatformRuntime::new();
            let next = WorkflowOrchestrator::execute_sequence(&mut r, steps.clone());
            for (a, b) in first.iter().zip(next.iter()) {
                assert_eq!(a.output, b.output);
            }
        }
    }
}
