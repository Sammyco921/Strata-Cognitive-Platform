use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::cognition::executive::engine::make_decision;
use crate::cognition::executive::types::ExecutiveContext;
use crate::cognition::goals::engine::{evaluate_all_goals, update_goal_state};
use crate::cognition::goals::types::{Goal, GoalState};
use crate::cognition::memory::engine::{compute_memory_snapshot, update_memory};
use crate::cognition::memory::types::{CognitiveMemoryState, MemoryUpdateEvent};
use crate::cognition::policy::engine::evaluate;
use crate::cognition::policy::types::PolicyRule;
use crate::cognition::semantic_interpreter::engine::interpret;
use crate::cognition::semantic_interpreter::types::{IntentType, SemanticIntent};
use crate::cognition::system::policy::engine::run_policy_layer;
use crate::cognition::system::policy::types::{PolicyCandidate, PolicyDecision, PolicyScore};
use crate::cognition::system::types::{CognitionSystemInput, CognitionSystemOutput};
use crate::cognition::trace::engine::record_trace;
use crate::cognition::trace::types::TraceRecord;
use crate::cognition::coherence::engine::verify_coherence;
use crate::cognition::event_translator::engine::translate;
use crate::cognition::execution_adapter::engine::{build_plan, execute_plan};
use crate::config::StrataConfig;
use crate::kernel::{Event, Kernel};
use crate::ontology::OntologyRegistry;
use crate::storage::Storage;

pub struct CognitiveLoop {
    pub kernel: Arc<RwLock<Kernel>>,
    pub memory: CognitiveMemoryState,
    pub goals: GoalState,
    pub config: StrataConfig,
    pub policy_rules: Vec<PolicyRule>,
    pub ontology: OntologyRegistry,
    pub trace_history: Vec<TraceRecord>,
}

impl CognitiveLoop {
    pub fn new(config: StrataConfig, storage: Option<Box<dyn Storage>>) -> Self {
        let kernel = match storage {
            Some(s) => {
                Kernel::from_storage(s).unwrap_or_else(|_| Kernel::new())
            }
            None => Kernel::new(),
        };

        let policy_rules = load_policy_rules(&config);

        CognitiveLoop {
            kernel: Arc::new(RwLock::new(kernel)),
            memory: CognitiveMemoryState::empty(),
            goals: GoalState { goals: BTreeMap::new() },
            config,
            policy_rules,
            ontology: OntologyRegistry::empty(),
            trace_history: Vec::new(),
        }
    }

    pub fn with_goal(mut self, goal: Goal) -> Self {
        self.goals.goals.insert(goal.id.clone(), goal);
        self
    }

    pub fn run_once(&mut self, input: &str) -> CognitionSystemOutput {
        let kernel_state = self.kernel.read().unwrap().state().clone();

        let system_input = CognitionSystemInput {
            raw_input: input.to_string(),
            policy_rules: self.policy_rules.clone(),
            kernel_state,
            ontology_registry: self.ontology.clone(),
            historical_traces: self.trace_history.clone(),
            previous_memory: self.memory.clone(),
            goal_state: self.goals.clone(),
        };

        let output = run_pipeline(system_input);

        self.memory = output.memory_snapshot.state.clone();
        self.goals = output.updated_goal_state.clone();
        self.trace_history.push(output.trace_record.clone());

        output
    }

    pub fn run(&mut self, input: &str) -> Vec<CognitionSystemOutput> {
        let max = self.config.max_iterations;
        let mut outputs = Vec::new();

        for _ in 0..max {
            let output = self.run_once(input);
            let done = output.executive_decision.selected_goal.is_none()
                && output.goal_evaluations.iter().all(|e| e.satisfied);
            outputs.push(output);
            if done {
                break;
            }
        }

        outputs
    }

    pub fn run_idle(&mut self) -> CognitionSystemOutput {
        let input = "idle_maintenance";
        self.run_once(input)
    }

    pub fn add_event(&mut self, event: Event) -> Result<(), crate::kernel::CommitError> {
        let mut kernel = self.kernel.write().unwrap();
        kernel.propose_and_commit(event)
    }

    pub fn kernel(&self) -> Arc<RwLock<Kernel>> {
        Arc::clone(&self.kernel)
    }

    pub fn memory_snapshot(&self) -> crate::cognition::memory::types::MemorySnapshot {
        compute_memory_snapshot(self.memory.clone())
    }

    pub fn event_count(&self) -> usize {
        self.kernel.read().unwrap().event_count()
    }
}

pub struct Session {
    pub id: String,
    pub kernel: Arc<RwLock<Kernel>>,
    pub memory: CognitiveMemoryState,
    pub goals: GoalState,
    pub config: StrataConfig,
    pub policy_rules: Vec<PolicyRule>,
    pub ontology: OntologyRegistry,
    pub trace_history: Vec<TraceRecord>,
}

impl Session {
    pub fn new(id: &str, kernel: Arc<RwLock<Kernel>>, config: StrataConfig) -> Self {
        let policy_rules = load_policy_rules(&config);
        Session {
            id: id.to_string(),
            kernel,
            memory: CognitiveMemoryState::empty(),
            goals: GoalState { goals: BTreeMap::new() },
            config,
            policy_rules,
            ontology: OntologyRegistry::empty(),
            trace_history: Vec::new(),
        }
    }

    pub fn with_goal(mut self, goal: Goal) -> Self {
        self.goals.goals.insert(goal.id.clone(), goal);
        self
    }

    pub fn run_once(&mut self, input: &str) -> CognitionSystemOutput {
        let kernel_state = self.kernel.read().unwrap().state().clone();

        let system_input = CognitionSystemInput {
            raw_input: input.to_string(),
            policy_rules: self.policy_rules.clone(),
            kernel_state,
            ontology_registry: self.ontology.clone(),
            historical_traces: self.trace_history.clone(),
            previous_memory: self.memory.clone(),
            goal_state: self.goals.clone(),
        };

        let output = run_pipeline(system_input);

        self.memory = output.memory_snapshot.state.clone();
        self.goals = output.updated_goal_state.clone();
        self.trace_history.push(output.trace_record.clone());

        output
    }

    pub fn event_count(&self) -> usize {
        self.kernel.read().unwrap().event_count()
    }

    pub fn add_event_via_kernel(&self, event: Event) -> Result<(), crate::kernel::CommitError> {
        let mut kernel = self.kernel.write().unwrap();
        kernel.propose_and_commit(event)
    }
}

pub struct BackgroundTask {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl BackgroundTask {
    pub fn spawn(kernel: Arc<RwLock<Kernel>>, config: StrataConfig, interval: Duration) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut tick = 0u64;
            loop {
                if stop_clone.load(Ordering::SeqCst) {
                    break;
                }
                let mut slept = Duration::from_millis(0);
                let step = Duration::from_millis(50);
                while slept < interval {
                    if stop_clone.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(step);
                    slept += step;
                }
                if stop_clone.load(Ordering::SeqCst) {
                    break;
                }
                run_maintenance(&kernel, &config, tick);
                tick += 1;
            }
        });
        BackgroundTask { stop, handle: Some(handle) }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for BackgroundTask {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run_maintenance(kernel: &Arc<RwLock<Kernel>>, config: &StrataConfig, tick: u64) {
    let kernel_state = kernel.read().unwrap().state().clone();
    let system_input = CognitionSystemInput {
        raw_input: format!("idle_maintenance_{}", tick),
        policy_rules: load_policy_rules(config),
        kernel_state,
        ontology_registry: OntologyRegistry::empty(),
        historical_traces: Vec::new(),
        previous_memory: CognitiveMemoryState::empty(),
        goal_state: GoalState { goals: BTreeMap::new() },
    };
    let _ = run_pipeline(system_input);
}

fn run_pipeline(input: CognitionSystemInput) -> CognitionSystemOutput {
    let semantic_response = interpret(&input.raw_input);
    let event_sequence = translate(semantic_response.clone());

    let goal_evaluations = evaluate_all_goals(
        &input.goal_state,
        &input.kernel_state,
        &input.ontology_registry,
        semantic_response.query.as_ref(),
    );
    let updated_goal_state = update_goal_state(&input.goal_state, &goal_evaluations);

    let default_intent = SemanticIntent::new("executive", IntentType::Unknown, BTreeMap::new(), BTreeMap::new());
    let default_score = PolicyScore::compute(0, 0, 0, 0, 0, 1.0, "executive");
    let default_candidate = PolicyCandidate::new(default_intent, default_score);
    let default_policy_decision = PolicyDecision::new(default_candidate, vec![], BTreeMap::new(), BTreeMap::new());

    let executive_context = ExecutiveContext {
        goals: updated_goal_state.clone(),
        memory_state: input.previous_memory.clone(),
        policy_decision: default_policy_decision,
    };
    let executive_decision = make_decision(&executive_context);

    let policy_decision = run_policy_layer(
        &semantic_response,
        &input.ontology_registry,
        &input.policy_rules,
        &input.historical_traces,
        &input.previous_memory,
    );

    let policy_result = evaluate(event_sequence.clone(), input.policy_rules);
    let execution_plan = build_plan(event_sequence.clone(), policy_result.clone());
    let execution_result = execute_plan(execution_plan.clone());

    let trace_record = record_trace(
        semantic_response.clone(),
        event_sequence.clone(),
        policy_result.clone(),
        execution_plan.clone(),
        execution_result.clone(),
    );

    let coherence_report = verify_coherence(
        &trace_record,
        &input.kernel_state,
        &input.ontology_registry,
    );

    let memory_event = MemoryUpdateEvent::from_trace_and_coherence(
        &trace_record,
        &coherence_report,
        &policy_decision,
    );

    let updated_memory = update_memory(input.previous_memory, &memory_event, &input.ontology_registry);
    let memory_snapshot = compute_memory_snapshot(updated_memory);

    CognitionSystemOutput {
        semantic_response,
        event_sequence,
        policy_decision,
        policy_result,
        execution_plan,
        execution_result,
        trace_record,
        coherence_report,
        memory_snapshot,
        goal_evaluations,
        updated_goal_state,
        executive_decision,
    }
}

fn load_policy_rules(config: &StrataConfig) -> Vec<PolicyRule> {
    if let Some(ref path) = config.policy_rules_path {
        if let Ok(content) = std::fs::read_to_string(path) {
            if let Ok(rules) = serde_json::from_str::<Vec<PolicyRule>>(&content) {
                return rules;
            }
        }
    }
    vec![PolicyRule::new("R001")]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::StrataConfig;
    use crate::cognition::goals::types::{GoalId, GoalPredicate, GoalStatus};

    fn test_loop() -> CognitiveLoop {
        let config = StrataConfig {
            storage_path: std::env::temp_dir().join(format!("strata_loop_test_{}", std::process::id())),
            ..Default::default()
        };
        CognitiveLoop::new(config, None)
    }

    #[test]
    fn test_run_once_produces_output() {
        let mut loop_ = test_loop();
        let output = loop_.run_once("find nodes");
        assert_eq!(output.semantic_response.intent.intent_type, IntentType::QueryGraph);
        assert!(!output.trace_record.trace_id.is_empty());
    }

    #[test]
    fn test_run_once_updates_memory() {
        let mut loop_ = test_loop();
        let _ = loop_.run_once("find nodes");
        assert!(loop_.memory.update_counter > 0);
    }

    #[test]
    fn test_run_once_adds_to_history() {
        let mut loop_ = test_loop();
        let _ = loop_.run_once("find nodes");
        assert_eq!(loop_.trace_history.len(), 1);
    }

    #[test]
    fn test_run_with_goal() {
        let mut loop_ = test_loop();
        loop_.goals.goals.insert(
            GoalId("g1".to_string()),
            Goal {
                id: GoalId("g1".to_string()),
                description: "test goal".to_string(),
                predicate: GoalPredicate::AlwaysSatisfied,
                status: GoalStatus::Pending,
            },
        );
        let outputs = loop_.run("find nodes");
        assert!(!outputs.is_empty());
        assert!(loop_.goals.goals[&GoalId("g1".to_string())].status == GoalStatus::Satisfied);
    }

    #[test]
    fn test_add_event() {
        let mut loop_ = test_loop();
        loop_.add_event(Event::CreateNode { id: 1, node_type: "test".to_string() }).unwrap();
        assert_eq!(loop_.event_count(), 1);
    }

    #[test]
    fn test_run_idle() {
        let mut loop_ = test_loop();
        let output = loop_.run_idle();
        assert!(!output.trace_record.trace_id.is_empty());
    }

    #[test]
    fn test_deterministic_run_once() {
        let mut loop_a = test_loop();
        let mut loop_b = test_loop();
        let a = loop_a.run_once("describe node 42");
        let b = loop_b.run_once("describe node 42");
        assert_eq!(a.trace_record.trace_id, b.trace_record.trace_id);
        assert_eq!(a.semantic_response.explanation, b.semantic_response.explanation);
    }

    #[test]
    fn test_multiple_run_once_accumulates_history() {
        let mut loop_ = test_loop();
        let _ = loop_.run_once("find nodes");
        let _ = loop_.run_once("describe graph");
        assert_eq!(loop_.trace_history.len(), 2);
    }

    fn shared_kernel() -> Arc<RwLock<Kernel>> {
        Arc::new(RwLock::new(Kernel::new()))
    }

    #[test]
    fn test_sessions_share_kernel() {
        let kernel = shared_kernel();
        let config = StrataConfig::default();
        let s1 = Session::new("s1", Arc::clone(&kernel), config.clone());
        let s2 = Session::new("s2", Arc::clone(&kernel), config);
        let _ = s1.add_event_via_kernel(Event::CreateNode { id: 1, node_type: "t".to_string() });
        assert_eq!(s1.event_count(), 1);
        assert_eq!(s2.event_count(), 1);
    }

    #[test]
    fn test_sessions_have_independent_memory_and_goals() {
        let kernel = shared_kernel();
        let config = StrataConfig::default();
        let mut s1 = Session::new("s1", Arc::clone(&kernel), config.clone());
        let s2 = Session::new("s2", Arc::clone(&kernel), config);
        let _ = s1.run_once("find nodes");
        assert!(s1.memory.update_counter > 0);
        assert_eq!(s2.memory.update_counter, 0);
        assert!(s2.goals.goals.is_empty());
    }

    #[test]
    fn test_background_task_runs_without_blocking() {
        let kernel = shared_kernel();
        let config = StrataConfig::default();
        let task = BackgroundTask::spawn(kernel, config, Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(250));
        task.stop();
    }
}