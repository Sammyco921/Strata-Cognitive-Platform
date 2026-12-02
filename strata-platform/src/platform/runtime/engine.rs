use super::kernel_bridge::{
    run_cognition_system, CognitionSystemInput, CognitionSystemOutput,
    CognitiveMemoryState, GoalState, GraphState, MemorySnapshot,
    OntologyRegistry, PolicyRule, TraceRecord,
};

use super::types::{KernelCall, KernelCallResult};

#[derive(Clone)]
pub struct PlatformRuntime {
    kernel_state: GraphState,
    ontology_registry: OntologyRegistry,
    historical_traces: Vec<TraceRecord>,
    previous_memory: CognitiveMemoryState,
    last_memory_snapshot: MemorySnapshot,
    goal_state: GoalState,
    policy_rules: Vec<PolicyRule>,
}

impl PlatformRuntime {
    pub fn new() -> Self {
        PlatformRuntime {
            kernel_state: GraphState::empty(),
            ontology_registry: OntologyRegistry::empty(),
            historical_traces: Vec::new(),
            previous_memory: CognitiveMemoryState::empty(),
            last_memory_snapshot: MemorySnapshot::from_state(CognitiveMemoryState::empty()),
            goal_state: GoalState { goals: std::collections::BTreeMap::new() },
            policy_rules: vec![PolicyRule::new("R001")],
        }
    }

    pub fn run(&mut self, call: KernelCall) -> KernelCallResult {
        let input = self.build_input(&call);
        let output = run_cognition_system(input);
        self.update_state(&output);
        let trace_id = output.trace_record.trace_id.clone();
        KernelCallResult { output, trace_id }
    }

    fn build_input(&self, call: &KernelCall) -> CognitionSystemInput {
        CognitionSystemInput {
            raw_input: call.raw_input.clone(),
            policy_rules: self.policy_rules.clone(),
            kernel_state: self.kernel_state.clone(),
            ontology_registry: self.ontology_registry.clone(),
            historical_traces: self.historical_traces.clone(),
            previous_memory: self.previous_memory.clone(),
            goal_state: self.goal_state.clone(),
        }
    }

    fn update_state(&mut self, output: &CognitionSystemOutput) {
        self.historical_traces.push(output.trace_record.clone());
        self.previous_memory = output.memory_snapshot.state.clone();
        self.last_memory_snapshot = output.memory_snapshot.clone();
        self.goal_state = output.updated_goal_state.clone();
    }

    pub fn kernel_state(&self) -> &GraphState {
        &self.kernel_state
    }

    pub fn memory(&self) -> &CognitiveMemoryState {
        &self.previous_memory
    }

    pub fn memory_snapshot(&self) -> &MemorySnapshot {
        &self.last_memory_snapshot
    }

    pub fn goal_state(&self) -> &GoalState {
        &self.goal_state
    }

    pub fn trace_count(&self) -> usize {
        self.historical_traces.len()
    }

    pub fn traces(&self) -> &[TraceRecord] {
        &self.historical_traces
    }

    pub fn get_trace(&self, trace_id: &str) -> Option<&TraceRecord> {
        self.historical_traces.iter().find(|t| t.trace_id == trace_id)
    }

    pub fn replay_trace(&self, trace_id: &str) -> Option<(CognitionSystemOutput, bool)> {
        let trace = self.get_trace(trace_id)?;
        let input = CognitionSystemInput {
            raw_input: trace.raw_input.clone(),
            policy_rules: self.policy_rules.clone(),
            kernel_state: self.kernel_state.clone(),
            ontology_registry: self.ontology_registry.clone(),
            historical_traces: self.historical_traces.clone(),
            previous_memory: self.previous_memory.clone(),
            goal_state: self.goal_state.clone(),
        };
        let output = run_cognition_system(input);
        let trace_matches = output.trace_record == *trace;
        Some((output, trace_matches))
    }

    pub fn set_kernel_state(&mut self, state: GraphState) {
        self.kernel_state = state;
    }

    pub fn set_ontology_registry(&mut self, registry: OntologyRegistry) {
        self.ontology_registry = registry;
    }
}

impl Default for PlatformRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_returns_output() {
        let mut runtime = PlatformRuntime::new();
        let call = KernelCall::new("find nodes");
        let result = runtime.run(call);
        assert!(!result.trace_id.is_empty());
        assert_eq!(result.output.stage_count(), 12);
    }

    #[test]
    fn test_identical_inputs_fresh_runtime_identical_outputs() {
        let mut a = PlatformRuntime::new();
        let mut b = PlatformRuntime::new();
        let call = KernelCall::new("find nodes");
        let result_a = a.run(call.clone());
        let result_b = b.run(call);
        assert_eq!(result_a.output, result_b.output);
    }

    #[test]
    fn test_trace_count_increments() {
        let mut runtime = PlatformRuntime::new();
        assert_eq!(runtime.trace_count(), 0);
        runtime.run(KernelCall::new("find nodes"));
        assert_eq!(runtime.trace_count(), 1);
        runtime.run(KernelCall::new("describe graph"));
        assert_eq!(runtime.trace_count(), 2);
    }

    #[test]
    fn test_determinism_across_fresh_runtimes_100_runs() {
        let call = KernelCall::new("find nodes");
        let mut first_runtime = PlatformRuntime::new();
        let first = first_runtime.run(call.clone());
        for _ in 0..100 {
            let mut r = PlatformRuntime::new();
            let next = r.run(call.clone());
            assert_eq!(first.output, next.output);
        }
    }

    #[test]
    fn test_memory_accumulates_across_calls() {
        let mut runtime = PlatformRuntime::new();
        let call = KernelCall::new("find nodes");
        runtime.run(call.clone());
        let memory_after_first = runtime.memory().clone();
        runtime.run(call.clone());
        let memory_after_second = runtime.memory();
        assert_ne!(memory_after_first.update_counter, memory_after_second.update_counter);
    }

    #[test]
    fn test_get_trace_by_id() {
        let mut runtime = PlatformRuntime::new();
        let call = KernelCall::new("find nodes");
        let result = runtime.run(call);
        let trace = runtime.get_trace(&result.trace_id);
        assert!(trace.is_some());
        assert_eq!(trace.unwrap().trace_id, result.trace_id);
    }

    #[test]
    fn test_replay_trace_matches() {
        let mut runtime = PlatformRuntime::new();
        let call = KernelCall::new("find nodes");
        let result = runtime.run(call);
        let (replayed, matches) = runtime.replay_trace(&result.trace_id).unwrap();
        assert!(matches);
        assert_eq!(replayed.trace_record, result.output.trace_record);
    }

    #[test]
    fn test_trace_list_ordering() {
        let mut runtime = PlatformRuntime::new();
        runtime.run(KernelCall::new("find nodes"));
        runtime.run(KernelCall::new("describe graph"));
        let traces = runtime.traces();
        assert_eq!(traces.len(), 2);
        assert_eq!(traces[0].raw_input, "find nodes");
        assert_eq!(traces[1].raw_input, "describe graph");
    }
}
