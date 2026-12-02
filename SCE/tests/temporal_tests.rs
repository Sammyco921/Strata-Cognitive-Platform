use std::collections::BTreeMap;

use strata_kill_test::cognition::temporal::types::*;
use strata_kill_test::cognition::temporal::engine::*;
use strata_kill_test::cognition::trace::types::TraceRecord;
use strata_kill_test::cognition::trace::engine::record_trace;
use strata_kill_test::cognition::semantic_interpreter::types::*;
use strata_kill_test::cognition::semantic_interpreter::engine::interpret;
use strata_kill_test::cognition::event_translator::engine::translate;
use strata_kill_test::cognition::event_translator::types::*;
use strata_kill_test::cognition::policy::types::*;
use strata_kill_test::cognition::policy::engine::evaluate;
use strata_kill_test::cognition::execution_adapter::engine::{build_plan, execute_plan};
use strata_kill_test::cognition::execution_adapter::types::*;

fn make_trace(input: &str) -> TraceRecord {
    let resp = interpret(input);
    let seq = translate(resp.clone());
    let policy = evaluate(seq.clone(), vec![PolicyRule::new("R001")]);
    let plan = build_plan(seq.clone(), policy.clone());
    let result = execute_plan(plan.clone());
    record_trace(resp, seq, policy, plan, result)
}

fn make_dummy_trace(id_suffix: &str) -> TraceRecord {
    let intent = SemanticIntent::new(
        &format!("input {}", id_suffix),
        IntentType::QueryGraph,
        BTreeMap::new(),
        BTreeMap::new(),
    );
    let query = Some(SemanticQuery::new());
    let semantic_response = SemanticResponse {
        intent: intent.clone(),
        query: query.clone(),
        explanation: "test".to_string(),
    };
    let event = ProposedEvent::new(
        "evt_0", "GraphQueryRequested", BTreeMap::new(), &intent.id,
    );
    let proposed_sequence = ProposedEventSequence::new(
        intent.clone(), query, vec![event],
    );
    let decisions = vec![PolicyDecision::new(
        "evt_0", PolicyStatus::Approved, "ok",
    )];
    let policy_result = PolicyEvaluationResult::new(
        proposed_sequence.clone(), decisions,
    );
    let cmd = KernelCommand::new(
        "cmd:evt_0", "QueryGraph", BTreeMap::new(), &intent.id, "evt_0",
    );
    let execution_plan = ExecutionPlan::new(
        &intent.id, vec![cmd],
    );
    let results = vec![ExecutionResult::new(
        "cmd:evt_0", true, "nodes=0; edges=0", None,
    )];
    let execution_result = ExecutionPlanResult::new(
        execution_plan.clone(), results,
    );
    TraceRecord::new(
        semantic_response, proposed_sequence, policy_result, execution_plan, execution_result,
    )
}

// ── Empty / Boundary ──────────────────────────────────────────────

#[test]
fn test_empty_window() {
    let w = TraceWindow::new();
    assert_eq!(w.len(), 0);
    assert!(w.is_empty());
}

#[test]
fn test_empty_analysis() {
    let report = analyze_temporal_consistency(TraceWindow::new());
    assert!(report.is_valid);
    assert!((report.score - 0.0).abs() < f64::EPSILON);
}

#[test]
fn test_single_trace_window() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    assert_eq!(w.len(), 1);
}

#[test]
fn test_single_trace_analysis() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
    assert!((report.score - 1.0).abs() < f64::EPSILON);
}

#[test]
fn test_single_trace_report_passed() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
    assert_eq!(report.violations.len(), 0);
}

// ── TraceWindow operations ───────────────────────────────────────

#[test]
fn test_window_add_and_get_and_len() {
    let mut w = TraceWindow::new();
    let t = make_dummy_trace("alpha");
    let tid = t.trace_id.clone();
    w.add(t);
    assert_eq!(w.len(), 1);
    assert!(w.get(&tid).is_some());
    assert_eq!(w.get(&tid).unwrap().trace_id, tid);
}

#[test]
fn test_window_insertion_order_insensitive() {
    let mut w1 = TraceWindow::new();
    w1.add(make_dummy_trace("z"));
    w1.add(make_dummy_trace("a"));
    let mut w2 = TraceWindow::new();
    w2.add(make_dummy_trace("a"));
    w2.add(make_dummy_trace("z"));
    let mut ids1: Vec<String> = w1.all_traces().iter().map(|t| t.trace_id.clone()).collect();
    let mut ids2: Vec<String> = w2.all_traces().iter().map(|t| t.trace_id.clone()).collect();
    ids1.sort();
    ids2.sort();
    assert_eq!(ids1, ids2);
}

#[test]
fn test_window_dedup_replaces() {
    let mut w = TraceWindow::new();
    w.add(make_dummy_trace("dedup"));
    w.add(make_dummy_trace("dedup"));
    assert_eq!(w.len(), 1);
}

#[test]
fn test_window_100_traces() {
    let mut w = TraceWindow::new();
    for i in 0..100 {
        w.add(make_dummy_trace(&format!("t{}", i)));
    }
    assert_eq!(w.len(), 100);
}

// ── Determinism ──────────────────────────────────────────────────

#[test]
fn test_deterministic_same_input_same_report() {
    let mut w1 = TraceWindow::new();
    w1.add(make_trace("find nodes"));
    w1.add(make_trace("describe node 42"));
    let mut w2 = TraceWindow::new();
    w2.add(make_trace("find nodes"));
    w2.add(make_trace("describe node 42"));
    assert_eq!(
        analyze_temporal_consistency(w1),
        analyze_temporal_consistency(w2)
    );
}

#[test]
fn test_deterministic_identical_windows_100_times() {
    let mut w = TraceWindow::new();
    w.add(make_trace("list nodes"));
    w.add(make_trace("list edges"));
    w.add(make_trace("find node 7"));
    let baseline = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        let r = analyze_temporal_consistency(w.clone());
        assert_eq!(r, baseline);
    }
}

#[test]
fn test_report_serialization_stable() {
    let mut w = TraceWindow::new();
    w.add(make_trace("test"));
    let r = analyze_temporal_consistency(w);
    let j = serde_json::to_string(&r).unwrap();
    for _ in 0..100 {
        assert_eq!(j, serde_json::to_string(&r).unwrap());
    }
}

#[test]
fn test_to_from_json_roundtrip() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    w.add(make_trace("describe node 42"));
    let report = analyze_temporal_consistency(w);
    let json = serde_json::to_string(&report).unwrap();
    let parsed: TemporalReport = serde_json::from_str(&json).unwrap();
    assert_eq!(report, parsed);
    assert_eq!(report.score.to_bits(), parsed.score.to_bits());
}

#[test]
fn test_score_bits_stable() {
    let mut w = TraceWindow::new();
    w.add(make_trace("test"));
    let bits = analyze_temporal_consistency(w.clone()).score.to_bits();
    for _ in 0..100 {
        assert_eq!(analyze_temporal_consistency(w.clone()).score.to_bits(), bits);
    }
}

// ── Valid scenarios ──────────────────────────────────────────────

#[test]
fn test_two_identical_traces_valid() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    w.add(make_trace("find nodes"));
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
    assert!((report.score - 1.0).abs() < f64::EPSILON);
}

#[test]
fn test_different_inputs_valid_when_stable() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    w.add(make_trace("describe node A"));
    w.add(make_trace("query graph with filters"));
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

#[test]
fn test_many_different_traces_valid() {
    let mut w = TraceWindow::new();
    for input in &["find nodes", "describe node 7", "query graph", "list edges", "search data"] {
        w.add(make_trace(input));
    }
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

#[test]
fn test_repeated_same_inputs_valid() {
    let mut w = TraceWindow::new();
    for _ in 0..10 {
        w.add(make_trace("find nodes"));
    }
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

// ── Violation detection ──────────────────────────────────────────

#[test]
fn test_entity_drift_detected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "entity_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "entity_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
    assert!(report.violations.iter().any(|v| v.code == "ENT001"));
}

#[test]
fn test_event_drift_detected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "event_1".to_string();
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "WrongCmd".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "event_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
    assert!(report.violations.len() >= 1);
}

#[test]
fn test_execution_drift_detected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "exec_1".to_string();
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "DifferentCmd".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "exec_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
}

#[test]
fn test_policy_drift_detected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "policy_1".to_string();
    if let Some(dec) = t1.policy_result.decisions.first_mut() {
        dec.status = PolicyStatus::Rejected;
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "policy_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
}

#[test]
fn test_kernel_drift_detected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "kernel_1".to_string();
    if let Some(res) = t1.execution_result.results.first_mut() {
        res.kernel_result = "different_state".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "kernel_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
}

// ── Violation metadata ───────────────────────────────────────────

#[test]
fn test_violation_has_code_message_and_ids() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "meta_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "meta_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    let v = report.violations.iter().find(|v| v.code == "ENT001").unwrap();
    assert!(!v.message.is_empty());
    assert!(!v.trace_ids.is_empty());
}

#[test]
fn test_violation_trace_ids_are_real_ids() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "real_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "real_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    let tid1 = t1.trace_id.clone();
    let tid2 = t2.trace_id.clone();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    let v = report.violations.iter().find(|v| v.code == "ENT001").unwrap();
    assert!(v.trace_ids.contains(&tid1));
    assert!(v.trace_ids.contains(&tid2));
}

#[test]
fn test_multiple_violation_codes_valid_rejected() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "multi_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "WrongCmd".to_string();
    }
    let mut t2 = make_trace("find Person");
    t2.trace_id = "multi_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(!report.is_valid);
}

// ── Score semantics ──────────────────────────────────────────────

#[test]
fn test_score_is_f64_precise() {
    let mut w = TraceWindow::new();
    w.add(make_trace("test"));
    let r = analyze_temporal_consistency(w);
    assert_eq!(r.score.to_bits(), 1.0f64.to_bits());
}

#[test]
fn test_score_clamped_0_to_1() {
    let mut w = TraceWindow::new();
    w.add(make_trace("test"));
    let r = analyze_temporal_consistency(w.clone());
    assert!(r.score >= 0.0);
    assert!(r.score <= 1.0);
    let zero = TemporalReport::new("", -1.0, vec![TemporalViolation::new("E", "x", vec![])]);
    assert_eq!(zero.score.to_bits(), 0.0f64.to_bits());
}

#[test]
fn test_perfect_score_is_valid() {
    let mut w = TraceWindow::new();
    w.add(make_trace("a"));
    w.add(make_trace("a"));
    let r = analyze_temporal_consistency(w);
    assert!(r.is_valid);
    assert!((r.score - 1.0).abs() < f64::EPSILON);
}

#[test]
fn test_zero_score_is_valid_empty() {
    let r = analyze_temporal_consistency(TraceWindow::new());
    assert!(r.is_valid);
    assert!((r.score - 0.0).abs() < f64::EPSILON);
}

// ── Ord / Eq / PartialEq for types ───────────────────────────────

#[test]
fn test_temporal_report_eq_same() {
    let a = TemporalReport::new("w", 1.0, vec![]);
    let b = TemporalReport::new("w", 1.0, vec![]);
    assert_eq!(a, b);
}

#[test]
fn test_temporal_report_eq_different_score() {
    let a = TemporalReport::new("w", 0.5, vec![]);
    let b = TemporalReport::new("w", 1.0, vec![]);
    assert_ne!(a, b);
}

#[test]
fn test_temporal_report_ord() {
    let low = TemporalReport::new("a", 0.3, vec![]);
    let high = TemporalReport::new("b", 0.9, vec![]);
    assert!(low < high);
    assert!(high > low);
}

#[test]
fn test_temporal_violation_ord() {
    let a = TemporalViolation::new("A", "x", vec![]);
    let b = TemporalViolation::new("B", "x", vec![]);
    assert!(a < b);
}

#[test]
fn test_trace_window_default_is_empty() {
    let w: TraceWindow = Default::default();
    assert!(w.is_empty());
}

// ── Integration with full pipeline ───────────────────────────────

#[test]
fn test_full_graph_query_pipeline() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find all nodes"));
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

#[test]
fn test_multi_step_pipeline_across_intents() {
    let mut w = TraceWindow::new();
    for input in &["find nodes", "describe node 99", "list edges", "search with filters"] {
        w.add(make_trace(input));
    }
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

// ── Event structure stability (EVT-T001) ─────────────────────────

#[test]
fn test_evt_t001_fires_when_event_maps_to_different_commands() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "evt_t001_1".to_string();
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "EventMapChanged".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "evt_t001_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "EVT-T001"));
}

// ── Trace consistency (TRC-T001) ─────────────────────────────────

#[test]
fn test_trc_t001_fires_when_trace_missing_stages() {
    let mut w = TraceWindow::new();
    let mut t = make_dummy_trace("empty_plan");
    t.execution_plan = ExecutionPlan::new("empty", vec![]);
    w.add(t);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "TRC-T001"));
}

#[test]
fn test_trc_t001_fires_when_trace_missing_policy() {
    let mut w = TraceWindow::new();
    let mut t = make_dummy_trace("empty_policy");
    t.policy_result = PolicyEvaluationResult::new(
        ProposedEventSequence::new(
            SemanticIntent::new("i", IntentType::QueryGraph, BTreeMap::new(), BTreeMap::new()),
            Some(SemanticQuery::new()),
            vec![],
        ),
        vec![],
    );
    w.add(t);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "TRC-T001"));
}

#[test]
fn test_trc_t001_fires_when_trace_missing_execution_result() {
    let mut w = TraceWindow::new();
    let mut t = make_dummy_trace("empty_result");
    t.execution_result = ExecutionPlanResult::new(t.execution_plan.clone(), vec![]);
    w.add(t);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "TRC-T001"));
}

#[test]
fn test_trc_t001_fires_when_multiple_traces_missing_stages() {
    let mut w = TraceWindow::new();
    let mut t1 = make_dummy_trace("bad1");
    t1.execution_result = ExecutionPlanResult::new(t1.execution_plan.clone(), vec![]);
    let mut t2 = make_dummy_trace("bad2");
    t2.execution_result = ExecutionPlanResult::new(t2.execution_plan.clone(), vec![]);
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "TRC-T001"));
}

// ── 100-run stability ────────────────────────────────────────────

#[test]
fn test_100_run_stability_empty() {
    let r = analyze_temporal_consistency(TraceWindow::new());
    for _ in 0..100 {
        assert_eq!(r, analyze_temporal_consistency(TraceWindow::new()));
    }
}

#[test]
fn test_100_run_stability_single() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(r, analyze_temporal_consistency(w.clone()));
    }
}

#[test]
fn test_100_run_stability_mixed() {
    let mut w = TraceWindow::new();
    w.add(make_trace("find nodes"));
    w.add(make_trace("describe node 42"));
    w.add(make_trace("list edges"));
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(r, analyze_temporal_consistency(w.clone()));
    }
}

#[test]
fn test_100_run_stability_with_entity_drift() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "edrift_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "edrift_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(r, analyze_temporal_consistency(w.clone()));
    }
}

// ── Fuzz / Edge ──────────────────────────────────────────────────

#[test]
fn test_entity_with_many_types_generates_one_violation() {
    let mut w = TraceWindow::new();
    let types = ["type_a", "type_b", "type_c", "type_d", "type_e"];
    for (i, t) in types.iter().enumerate() {
        let mut tr = make_trace(&format!("find X{}", i));
        tr.semantic_response.intent.extracted_entities.insert("X".to_string(), t.to_string());
        w.add(tr);
    }
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "ENT001"));
}

#[test]
fn test_violations_sorted_by_code() {
    let mut w = TraceWindow::new();
    // Inject ENT001 and EVT-T001 violations
    let mut t1 = make_trace("find Person");
    t1.trace_id = "sort_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "DiffCmd".to_string();
    }
    let mut t2 = make_trace("find Person");
    t2.trace_id = "sort_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    let codes: Vec<&str> = report.violations.iter().map(|v| v.code.as_str()).collect();
    assert!(codes.windows(2).all(|w| w[0] <= w[1]));
}

// ── TemporalInvariant ────────────────────────────────────────────

#[test]
fn test_temporal_invariant_creation() {
    let inv = TemporalInvariant::new("ENT001", "Entity stability", TemporalScope::PerEntity);
    assert_eq!(inv.id, "ENT001");
    assert_eq!(inv.scope, TemporalScope::PerEntity);
}

#[test]
fn test_temporal_invariant_scope_ordering() {
    assert!(TemporalScope::Global < TemporalScope::PerEntity);
    assert!(TemporalScope::PerEntity < TemporalScope::PerEventType);
}

#[test]
fn test_temporal_top_level_exports() {
    use strata_kill_test::cognition::temporal;
    let _w = temporal::TraceWindow::new();
    let _r = temporal::analyze_temporal_consistency(temporal::TraceWindow::new());
}

// ── Entity consistency (no drift) ────────────────────────────────

#[test]
fn test_entity_consistency_across_traces() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "econs_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "econs_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.is_valid);
}

// ── POL-T001: policy decision drift ──────────────────────────────

#[test]
fn test_policy_drift_detected_pol_t001() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "pol_1".to_string();
    if let Some(dec) = t1.policy_result.decisions.first_mut() {
        dec.status = PolicyStatus::Rejected;
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "pol_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "POL-T001"));
}

// ── KRN-T001: kernel transition drift ────────────────────────────

#[test]
fn test_kernel_drift_detected_krn_t001() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "krn_1".to_string();
    if let Some(res) = t1.execution_result.results.first_mut() {
        res.kernel_result = "different_state".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "krn_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "KRN-T001"));
}

// ── EXE-T001: execution determinism drift ────────────────────────

#[test]
fn test_execution_drift_detected_exe_t001() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "exe_1".to_string();
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "ExecutionDrifted".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "exe_2".to_string();
    w.add(t1);
    w.add(t2);
    let report = analyze_temporal_consistency(w);
    assert!(report.violations.iter().any(|v| v.code == "EXE-T001"));
}

// ── 100-run on each violation type ───────────────────────────────

#[test]
fn test_100_run_entity_drift_stable() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find Person");
    t1.trace_id = "100ent_1".to_string();
    t1.semantic_response.intent.extracted_entities.insert("Person".to_string(), "human".to_string());
    let mut t2 = make_trace("find Person");
    t2.trace_id = "100ent_2".to_string();
    t2.semantic_response.intent.extracted_entities.insert("Person".to_string(), "robot".to_string());
    w.add(t1);
    w.add(t2);
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(
            r.violations.iter().any(|v| v.code == "ENT001"),
            analyze_temporal_consistency(w.clone()).violations.iter().any(|v| v.code == "ENT001")
        );
    }
}

#[test]
fn test_100_run_event_drift_stable() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "100evt_1".to_string();
    if let Some(cmd) = t1.execution_plan.commands.first_mut() {
        cmd.command_type = "Drifted".to_string();
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "100evt_2".to_string();
    w.add(t1);
    w.add(t2);
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(
            r.violations.len(),
            analyze_temporal_consistency(w.clone()).violations.len()
        );
    }
}

#[test]
fn test_100_run_policy_drift_stable() {
    let mut w = TraceWindow::new();
    let mut t1 = make_trace("find nodes");
    t1.trace_id = "100pol_1".to_string();
    if let Some(dec) = t1.policy_result.decisions.first_mut() {
        dec.status = PolicyStatus::Rejected;
    }
    let mut t2 = make_trace("find nodes");
    t2.trace_id = "100pol_2".to_string();
    w.add(t1);
    w.add(t2);
    let r = analyze_temporal_consistency(w.clone());
    for _ in 0..100 {
        assert_eq!(
            r.violations.iter().any(|v| v.code == "POL-T001"),
            analyze_temporal_consistency(w.clone()).violations.iter().any(|v| v.code == "POL-T001")
        );
    }
}
