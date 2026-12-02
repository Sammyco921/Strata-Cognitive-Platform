use serde::{Deserialize, Serialize};

use crate::cognition::event_translator::types::ProposedEventSequence;
use crate::cognition::policy::engine::evaluate;
use crate::cognition::policy::types::{PolicyDecision, PolicyRule, PolicyStatus};

/// Result of a policy dry-run against a proposed event sequence.
/// Pure: never mutates the kernel or storage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimOutcome {
    pub decisions: Vec<PolicyDecision>,
    pub blocked: usize,
    pub modified: usize,
    pub approved: usize,
    pub deferred: usize,
    pub explanation: String,
}

impl SimOutcome {
    fn from_decisions(decisions: Vec<PolicyDecision>) -> Self {
        let approved = decisions.iter().filter(|d| d.status == PolicyStatus::Approved).count();
        let blocked = decisions.iter().filter(|d| d.status == PolicyStatus::Rejected).count();
        let modified = decisions.iter().filter(|d| d.status == PolicyStatus::Modified).count();
        let deferred = decisions.iter().filter(|d| d.status == PolicyStatus::Deferred).count();
        let explanation = format!(
            "events={}; approved={}; blocked={}; modified={}; deferred={}",
            decisions.len(),
            approved,
            blocked,
            modified,
            deferred
        );
        SimOutcome { decisions, blocked, modified, approved, deferred, explanation }
    }
}

/// Simulate policy evaluation over an already-translated event sequence.
pub fn simulate(sequence: &ProposedEventSequence, rules: &[PolicyRule]) -> SimOutcome {
    let result = evaluate(sequence.clone(), rules.to_vec());
    SimOutcome::from_decisions(result.decisions)
}

/// Simulate a full interpret → translate → policy dry-run for raw input.
pub fn simulate_input(raw: &str, rules: &[PolicyRule]) -> SimOutcome {
    use crate::cognition::semantic_interpreter::engine::interpret;
    use crate::cognition::event_translator::engine::translate;

    let response = interpret(raw);
    let sequence = translate(response);
    simulate(&sequence, rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allow_all_approves() {
        let out = simulate_input("find nodes", &[PolicyRule::new("R001")]);
        assert_eq!(out.blocked, 0);
        assert!(out.approved > 0);
    }

    #[test]
    fn test_forbidden_property_blocks() {
        let mut rule = PolicyRule::new("R001");
        rule.applies_to_event_type = Some("NodeFilterEvent".to_string());
        rule.forbidden_properties
            .insert("filter_value".to_string(), "true".to_string());
        let out = simulate_input("find nodes danger:true", &[rule]);
        assert!(out.blocked > 0);
    }

    #[test]
    fn test_required_property_modifies() {
        let mut rule = PolicyRule::new("R001");
        rule.required_properties
            .insert("owner".to_string(), "required".to_string());
        let out = simulate_input("find nodes", &[rule]);
        assert!(out.modified > 0);
    }

    #[test]
    fn test_simulate_is_deterministic_100_runs() {
        let rules = vec![PolicyRule::new("R001")];
        let first = simulate_input("describe node 42", &rules);
        for _ in 0..100 {
            let next = simulate_input("describe node 42", &rules);
            assert_eq!(first, next);
        }
    }

    #[test]
    fn test_explanation_format() {
        let out = simulate_input("find nodes", &[]);
        assert!(out.explanation.starts_with("events="));
        assert!(out.explanation.contains("approved="));
        assert!(out.explanation.contains("blocked="));
    }
}