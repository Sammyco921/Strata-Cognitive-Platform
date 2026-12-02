// Single gateway for all kernel (strata_kill_test) imports.
// No other file in this crate should import from strata_kill_test directly.
// This ensures kernel-boundary isolation is explicit and auditable.

pub(crate) use strata_kill_test::cognition::coherence::types::CoherenceReport;
// CoherenceScore is re-exported for tests (construction via CoherenceScore::new).
#[cfg_attr(not(test), allow(unused_imports))]
pub(crate) use strata_kill_test::cognition::coherence::types::CoherenceScore;
pub(crate) use strata_kill_test::cognition::event_translator::types::ProposedEventSequence;
pub(crate) use strata_kill_test::cognition::execution_adapter::types::ExecutionPlanResult;
pub(crate) use strata_kill_test::cognition::goals::types::{GoalEvaluation, GoalState};
pub(crate) use strata_kill_test::cognition::memory::types::{CognitiveMemoryState, MemorySnapshot};
pub(crate) use strata_kill_test::cognition::policy::types::{PolicyEvaluationResult, PolicyRule, PolicyStatus};
pub(crate) use strata_kill_test::cognition::policy::simulator::{simulate_input, SimOutcome};
pub(crate) use strata_kill_test::cognition::policy::engine::load_rules_from_file;
pub(crate) use strata_kill_test::cognition::semantic_interpreter::types::SemanticResponse;
pub(crate) use strata_kill_test::cognition::system::engine::run_cognition_system;
pub(crate) use strata_kill_test::cognition::system::policy::types::PolicyDecision;
pub(crate) use strata_kill_test::cognition::system::types::{CognitionSystemInput, CognitionSystemOutput};
pub(crate) use strata_kill_test::cognition::trace::types::TraceRecord;
pub(crate) use strata_kill_test::kernel::GraphState;
pub(crate) use strata_kill_test::ontology::OntologyRegistry;
pub(crate) use strata_kill_test::config::StrataConfig;
pub(crate) use strata_kill_test::verification::replay_diff::{ReplayDiff, verify_trace as verify_trace_record};
