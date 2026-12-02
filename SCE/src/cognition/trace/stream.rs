use serde::{Deserialize, Serialize};

use crate::cognition::semantic_interpreter::types::IntentType;
use crate::cognition::policy::types::PolicyStatus;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TraceStep {
    IntentClassified {
        intent_type: IntentType,
        confidence: f64,
    },
    EventsProposed {
        count: usize,
    },
    PolicyEvaluated {
        approved: usize,
        rejected: usize,
        deferred: usize,
    },
    PlanBuilt {
        command_count: usize,
    },
    CommandExecuting {
        command_id: String,
        command_type: String,
    },
    CommandExecuted {
        command_id: String,
        success: bool,
    },
    CoherenceChecked {
        score: f64,
        is_valid: bool,
    },
    MemoryUpdated {
        update_counter: u64,
    },
    GoalEvaluated {
        goal_id: String,
        satisfied: bool,
    },
    ExecutiveDecided {
        selected_goal: Option<String>,
    },
    Complete {
        trace_id: String,
    },
}

#[derive(Debug, Clone)]
pub struct TraceStream {
    steps: Vec<TraceStep>,
    position: usize,
}

impl TraceStream {
    pub fn new(steps: Vec<TraceStep>) -> Self {
        TraceStream { steps, position: 0 }
    }

    pub fn next_step(&mut self) -> Option<&TraceStep> {
        if self.position < self.steps.len() {
            let step = &self.steps[self.position];
            self.position += 1;
            Some(step)
        } else {
            None
        }
    }

    pub fn remaining(&self) -> usize {
        self.steps.len() - self.position
    }

    pub fn is_complete(&self) -> bool {
        self.position >= self.steps.len()
    }

    pub fn all_steps(&self) -> &[TraceStep] {
        &self.steps
    }
}

impl Iterator for TraceStream {
    type Item = TraceStep;

    fn next(&mut self) -> Option<Self::Item> {
        if self.position < self.steps.len() {
            let step = self.steps[self.position].clone();
            self.position += 1;
            Some(step)
        } else {
            None
        }
    }
}

pub fn build_trace_steps(output: &crate::cognition::system::types::CognitionSystemOutput) -> Vec<TraceStep> {
    let mut steps = Vec::new();

    steps.push(TraceStep::IntentClassified {
        intent_type: output.semantic_response.intent.intent_type.clone(),
        confidence: output.semantic_response.intent.confidence,
    });

    steps.push(TraceStep::EventsProposed {
        count: output.event_sequence.events.len(),
    });

    let approved = output.policy_result.decisions.iter()
        .filter(|d| d.status == PolicyStatus::Approved).count();
    let rejected = output.policy_result.decisions.iter()
        .filter(|d| d.status == PolicyStatus::Rejected).count();
    let deferred = output.policy_result.decisions.iter()
        .filter(|d| d.status == PolicyStatus::Deferred).count();

    steps.push(TraceStep::PolicyEvaluated { approved, rejected, deferred });

    steps.push(TraceStep::PlanBuilt {
        command_count: output.execution_plan.commands.len(),
    });

    for cmd in &output.execution_plan.commands {
        steps.push(TraceStep::CommandExecuting {
            command_id: cmd.id.clone(),
            command_type: cmd.command_type.clone(),
        });
    }

    for result in &output.execution_result.results {
        steps.push(TraceStep::CommandExecuted {
            command_id: result.command_id.clone(),
            success: result.success,
        });
    }

    steps.push(TraceStep::CoherenceChecked {
        score: output.coherence_report.score.value(),
        is_valid: output.coherence_report.is_valid,
    });

    steps.push(TraceStep::MemoryUpdated {
        update_counter: output.memory_snapshot.state.update_counter,
    });

    for eval in &output.goal_evaluations {
        steps.push(TraceStep::GoalEvaluated {
            goal_id: eval.goal_id.0.clone(),
            satisfied: eval.satisfied,
        });
    }

    steps.push(TraceStep::ExecutiveDecided {
        selected_goal: output.executive_decision.selected_goal.as_ref().map(|g| g.0.clone()),
    });

    steps.push(TraceStep::Complete {
        trace_id: output.trace_record.trace_id.clone(),
    });

    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cognition::system::engine::run_cognition_system;
    use crate::cognition::system::types::CognitionSystemInput;
    use crate::cognition::policy::types::PolicyRule;
    use crate::kernel::GraphState;
    use crate::ontology::OntologyRegistry;

    #[test]
    fn test_trace_stream_empty() {
        let stream = TraceStream::new(vec![]);
        assert!(stream.is_complete());
        assert_eq!(stream.remaining(), 0);
    }

    #[test]
    fn test_trace_stream_iteration() {
        let steps = vec![
            TraceStep::IntentClassified { intent_type: IntentType::QueryGraph, confidence: 1.0 },
            TraceStep::Complete { trace_id: "t1".into() },
        ];
        let mut stream = TraceStream::new(steps);
        assert_eq!(stream.next(), Some(TraceStep::IntentClassified { intent_type: IntentType::QueryGraph, confidence: 1.0 }));
        assert_eq!(stream.next(), Some(TraceStep::Complete { trace_id: "t1".into() }));
        assert_eq!(stream.next(), None);
    }

    #[test]
    fn test_build_trace_steps_from_output() {
        let input = CognitionSystemInput::new(
            "find nodes",
            vec![PolicyRule::new("R001")],
            GraphState::empty(),
            OntologyRegistry::empty(),
        );
        let output = run_cognition_system(input);
        let steps = build_trace_steps(&output);

        assert!(!steps.is_empty());
        assert!(matches!(steps[0], TraceStep::IntentClassified { .. }));
        assert!(matches!(steps.last().unwrap(), TraceStep::Complete { .. }));
    }

    #[test]
    fn test_trace_stream_from_output() {
        let input = CognitionSystemInput::new(
            "describe node 42",
            vec![PolicyRule::new("R001")],
            GraphState::empty(),
            OntologyRegistry::empty(),
        );
        let output = run_cognition_system(input);
        let steps = build_trace_steps(&output);
        let stream = TraceStream::new(steps);

        let collected: Vec<TraceStep> = stream.collect();
        assert!(!collected.is_empty());
        assert!(matches!(collected.last().unwrap(), TraceStep::Complete { .. }));
    }

    #[test]
    fn test_trace_step_serialization() {
        let step = TraceStep::IntentClassified {
            intent_type: IntentType::QueryGraph,
            confidence: 0.95,
        };
        let json = serde_json::to_string(&step).unwrap();
        let parsed: TraceStep = serde_json::from_str(&json).unwrap();
        assert_eq!(step, parsed);
    }
}