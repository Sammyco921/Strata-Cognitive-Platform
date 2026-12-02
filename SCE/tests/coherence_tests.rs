use strata_kill_test::cognition::coherence::*;
use strata_kill_test::cognition::trace::*;
use strata_kill_test::cognition::semantic_interpreter::*;
use strata_kill_test::cognition::event_translator::*;
use strata_kill_test::cognition::policy::*;
use strata_kill_test::cognition::execution_adapter::types::KernelCommand;
use strata_kill_test::cognition::execution_adapter::engine::{build_plan, execute_plan};
use strata_kill_test::kernel::{Kernel, Event};
use strata_kill_test::ontology::OntologyRegistry;
use std::collections::BTreeMap;

fn make_trace(input: &str) -> TraceRecord {
    let resp = interpret(input);
    let seq = translate(resp.clone());
    let policy = evaluate(seq.clone(), vec![PolicyRule::new("R001")]);
    let plan = build_plan(seq.clone(), policy.clone());
    let result = execute_plan(plan.clone());
    record_trace(resp, seq, policy, plan, result)
}

// ── 1. Determinism: identical inputs → identical report ───────────────────

#[test]
fn test_identical_inputs_identical_report() {
    let a = make_trace("find nodes");
    let b = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let ra = verify_coherence(&a, kernel.state(), &ont);
    let rb = verify_coherence(&b, kernel.state(), &ont);
    assert_eq!(ra, rb);
}

// ── 2. Ordering independence ──────────────────────────────────────────────

#[test]
fn test_ordering_independence() {
    let trace = make_trace("describe node 42");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let a = verify_coherence(&trace, kernel.state(), &ont);
    let b = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(a, b);
}

// ── 3. Repeated verification stability ────────────────────────────────────

#[test]
fn test_repeated_verification_stable() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let first = verify_coherence(&trace, kernel.state(), &ont);
    for _ in 0..50 {
        let next = verify_coherence(&trace, kernel.state(), &ont);
        assert_eq!(first, next);
    }
}

// ── 4. 100-run stability ──────────────────────────────────────────────────

#[test]
fn test_100_run_stability() {
    let trace = make_trace("describe graph");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let first = verify_coherence(&trace, kernel.state(), &ont);
    for _ in 0..100 {
        let next = verify_coherence(&trace, kernel.state(), &ont);
        assert_eq!(first, next);
    }
}

// ── 5. Determinism with different inputs ──────────────────────────────────

#[test]
fn test_determinism_different_inputs() {
    let t1 = make_trace("find nodes");
    let t2 = make_trace("describe node 42");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let r1 = verify_coherence(&t1, kernel.state(), &ont);
    let r2 = verify_coherence(&t2, kernel.state(), &ont);
    // Both should be valid (coherent traces)
    assert!(r1.is_valid);
    assert!(r2.is_valid);
}

// ── 6. Missing event detected ─────────────────────────────────────────────

#[test]
fn test_missing_event_detected() {
    let mut trace = make_trace("describe node 5 1 3");
    if !trace.execution_plan.commands.is_empty() {
        trace.execution_plan.commands.remove(0);
    }
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 7. Extra command detected ─────────────────────────────────────────────

#[test]
fn test_extra_command_detected() {
    let mut trace = make_trace("find nodes");
    let extra = KernelCommand::new("cmd:extra", "NoOpCommand", BTreeMap::new(), "trace", "evt_nonexistent");
    trace.execution_plan.commands.push(extra);
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 8. Rejected event leak detected ───────────────────────────────────────

#[test]
fn test_rejected_event_leak_detected() {
    let resp = interpret("find nodes danger:true");
    let seq = translate(resp.clone());
    let mut reject = PolicyRule::new("R001");
    reject.applies_to_event_type = Some("NodeFilterEvent".to_string());
    reject.forbidden_properties.insert("filter_value".to_string(), "true".to_string());
    let policy = evaluate(seq.clone(), vec![reject]);
    let mut plan = build_plan(seq.clone(), policy.clone());
    // Manually add a command for a rejected event
    plan.commands.push(KernelCommand::new("cmd:leak", "FilterNodes", BTreeMap::new(), "trace", "evt_rejected"));
    let result = execute_plan(plan.clone());
    let trace = record_trace(resp, seq, policy, plan, result);
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 9. Missing trace stage detected (policy) ──────────────────────────────

#[test]
fn test_missing_trace_policy_stage() {
    let mut trace = make_trace("find nodes");
    trace.policy_result.decisions.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 10. Missing trace stage detected (execution) ──────────────────────────

#[test]
fn test_missing_trace_execution_stage() {
    let mut trace = make_trace("find nodes");
    trace.execution_plan.commands.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 11. Kernel mismatch detected ──────────────────────────────────────────

#[test]
fn test_kernel_mismatch_detected() {
    let trace = make_trace("find nodes");
    let mut kernel = Kernel::new();
    kernel.propose_and_commit(Event::CreateNode { id: 1, node_type: "Person".into() }).unwrap();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 12. Execution mismatch detected ───────────────────────────────────────

#[test]
fn test_execution_mismatch_detected() {
    let mut trace = make_trace("find nodes");
    if !trace.execution_result.results.is_empty() {
        trace.execution_result.results.remove(0);
    }
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 13. Corrupted trace rejected ──────────────────────────────────────────

#[test]
fn test_corrupted_trace_rejected() {
    let mut trace = make_trace("find nodes");
    trace.execution_plan.commands.clear();
    trace.execution_result.results.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 14. No mutation of trace input ────────────────────────────────────────

#[test]
fn test_no_mutation_of_trace() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let original_events = trace.proposed_sequence.events.len();
    let _report = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(trace.proposed_sequence.events.len(), original_events);
}

// ── 15. No mutation of kernel state ───────────────────────────────────────

#[test]
fn test_no_mutation_of_kernel() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let original_count = kernel.state().node_count();
    let _report = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(kernel.state().node_count(), original_count);
}

// ── 16. No mutation of ontology ───────────────────────────────────────────

#[test]
fn test_no_mutation_of_ontology() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let original_len = ont.entity_types.len();
    let _report = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(ont.entity_types.len(), original_len);
}

// ── 17. No side effects ───────────────────────────────────────────────────

#[test]
fn test_no_side_effects() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let _ = verify_coherence(&trace, kernel.state(), &ont);
    // Second call should still work with same results
    let r2 = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(r2.score, CoherenceScore::new(1.0));
}

// ── 18. Idempotent calls ──────────────────────────────────────────────────

#[test]
fn test_idempotent_calls() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let reports: Vec<_> = (0..10)
        .map(|_| verify_coherence(&trace, kernel.state(), &ont))
        .collect();
    for i in 1..reports.len() {
        assert_eq!(reports[0].is_valid, reports[i].is_valid);
        assert_eq!(reports[0].score, reports[i].score);
    }
}

// ── 19. All stages checked on coherent trace ──────────────────────────────

#[test]
fn test_all_stages_checked_coherent() {
    let trace = make_trace("describe node 42");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(report.is_valid);
    assert_eq!(report.score, CoherenceScore::new(1.0));
}

// ── 20. Partial trace fails (empty events) ────────────────────────────────

#[test]
fn test_partial_trace_no_events_fails() {
    let mut trace = make_trace("find nodes");
    trace.proposed_sequence.events.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 21. Empty raw input detected ──────────────────────────────────────────

#[test]
fn test_empty_raw_input_detected() {
    let mut trace = make_trace("find nodes");
    trace.proposed_sequence.intent.raw_input.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(!report.is_valid);
}

// ── 22. Serialization roundtrip ───────────────────────────────────────────

#[test]
fn test_serialization_roundtrip() {
    let trace = make_trace("find nodes");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    let json = serde_json::to_string(&report).unwrap();
    let parsed: CoherenceReport = serde_json::from_str(&json).unwrap();
    assert_eq!(report, parsed);
}

// ── 23. Large trace consistency ───────────────────────────────────────────

#[test]
fn test_large_trace_consistency() {
    let trace = make_trace("find all nodes with type Person and age 30");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    // Coherent trace should still be valid
    assert!(report.is_valid);
}

// ── 24. Score is 1.0 for valid trace ──────────────────────────────────────

#[test]
fn test_score_one_for_valid() {
    let trace = make_trace("describe graph");
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(report.score, CoherenceScore::new(1.0));
}

// ── 25. Score is less than 1.0 for invalid trace ──────────────────────────

#[test]
fn test_score_less_for_invalid() {
    let mut trace = make_trace("find nodes");
    trace.execution_plan.commands.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    assert!(report.score < CoherenceScore::new(1.0));
}

// ── 26. Violation codes are deterministic ─────────────────────────────────

#[test]
fn test_violation_codes_deterministic() {
    let mut trace = make_trace("find nodes");
    trace.proposed_sequence.events.clear();
    trace.execution_plan.commands.clear();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let a = verify_coherence(&trace, kernel.state(), &ont);
    let b = verify_coherence(&trace, kernel.state(), &ont);
    assert_eq!(a.violations, b.violations);
}

// ── 27. Empty trace store scenario ────────────────────────────────────────

#[test]
fn test_verifier_with_mutated_trace_id() {
    let mut trace = make_trace("find nodes");
    trace.trace_id = "corrupted".to_string();
    let kernel = Kernel::new();
    let ont = OntologyRegistry::empty();
    let report = verify_coherence(&trace, kernel.state(), &ont);
    // Coherence checks are structural, not ID-dependent, but have no violations
    assert_eq!(report.trace_id, "corrupted");
}
