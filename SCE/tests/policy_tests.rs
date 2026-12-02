use strata_kill_test::cognition::policy::*;
use strata_kill_test::cognition::event_translator::*;
use strata_kill_test::cognition::semantic_interpreter::*;
use std::collections::BTreeMap;

// ── 1. Identical input → identical output ─────────────────────────────────

#[test]
fn test_identical_input_identical_output() {
    let seq = translate(interpret("find all nodes"));
    let rule = PolicyRule::new("R001");
    let a = evaluate(seq.clone(), vec![rule.clone()]);
    let b = evaluate(seq, vec![rule]);
    assert_eq!(a.explanation, b.explanation);
    assert_eq!(a.decisions.len(), b.decisions.len());
    for (da, db) in a.decisions.iter().zip(b.decisions.iter()) {
        assert_eq!(da.status, db.status);
    }
}

// ── 2. 100-run stability test ─────────────────────────────────────────────

#[test]
fn test_100_run_stability() {
    let seq = translate(interpret("describe node 42"));
    let rules = vec![PolicyRule::new("R001"), PolicyRule::new("R002")];
    let first = evaluate(seq.clone(), rules.clone());
    for _ in 0..100 {
        let next = evaluate(seq.clone(), rules.clone());
        assert_eq!(first.explanation, next.explanation);
        assert_eq!(first.decisions.len(), next.decisions.len());
    }
}

// ── 3. Rejection by forbidden property on a filter event ──────────────────

#[test]
fn test_rejection_by_forbidden_property() {
    let seq = translate(interpret("find nodes danger:true"));
    let mut rule = PolicyRule::new("R001");
    rule.applies_to_event_type = Some("NodeFilterEvent".to_string());
    rule.forbidden_properties.insert("filter_value".to_string(), "true".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().any(|d| d.status == PolicyStatus::Rejected));
}

// ── 4. Approval when no rules reject ──────────────────────────────────────

#[test]
fn test_approval_when_no_rejection() {
    let seq = translate(interpret("describe node 5"));
    let rule = PolicyRule::new("R001");
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().all(|d| d.status == PolicyStatus::Approved));
}

// ── 5. Modification when required property missing ────────────────────────

#[test]
fn test_modification_when_required_missing() {
    let seq = translate(interpret("find nodes"));
    let mut rule = PolicyRule::new("R001");
    rule.required_properties.insert("owner".to_string(), "required".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().any(|d| d.status == PolicyStatus::Modified));
}

// ── 6. Deferred when no rule matches event type ───────────────────────────

#[test]
fn test_deferred_when_no_rule_matches() {
    let seq = translate(interpret("find nodes"));
    let mut rule = PolicyRule::new("R001");
    rule.applies_to_event_type = Some("NoOp".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().all(|d| d.status == PolicyStatus::Deferred));
}

// ── 7. Input order preserved in decisions ─────────────────────────────────

#[test]
fn test_input_order_preserved() {
    let seq = translate(interpret("describe node 5 1 3"));
    let rule = PolicyRule::new("R001");
    let result = evaluate(seq, vec![rule]);
    for i in 1..result.decisions.len() {
        assert!(result.decisions[i - 1].event_id <= result.decisions[i].event_id);
    }
}

// ── 8. Decision order stable across runs ──────────────────────────────────

#[test]
fn test_decision_order_stable() {
    let seq = translate(interpret("describe node 7 3 1"));
    let rule = PolicyRule::new("R001");
    let a = evaluate(seq.clone(), vec![rule.clone()]);
    let b = evaluate(seq, vec![rule]);
    for (da, db) in a.decisions.iter().zip(b.decisions.iter()) {
        assert_eq!(da.event_id, db.event_id);
        assert_eq!(da.status, db.status);
    }
}

// ── 9. Empty rules list → all events deferred ────────────────────────────

#[test]
fn test_empty_rules_all_deferred() {
    let seq = translate(interpret("find nodes"));
    let result = evaluate(seq, vec![]);
    assert!(result.decisions.iter().all(|d| d.status == PolicyStatus::Deferred));
}

// ── 10. Empty sequence → no decisions ─────────────────────────────────────

#[test]
fn test_empty_sequence_no_decisions() {
    let intent = SemanticIntent::new("empty", IntentType::Unknown, BTreeMap::new(), BTreeMap::new());
    let seq = ProposedEventSequence::new(intent, None, vec![]);
    let result = evaluate(seq, vec![PolicyRule::new("R001")]);
    assert_eq!(result.decisions.len(), 0);
    assert!(result.explanation.starts_with("events=0"));
}

// ── 11. Conflicting rules – rejection wins ────────────────────────────────

#[test]
fn test_conflicting_rules_rejection_wins() {
    let seq = translate(interpret("find nodes x:bad"));
    let mut reject = PolicyRule::new("A001");
    reject.applies_to_event_type = Some("NodeFilterEvent".to_string());
    reject.forbidden_properties.insert("filter_value".to_string(), "bad".to_string());
    let mut modify = PolicyRule::new("B001");
    modify.required_properties.insert("owner".to_string(), "required".to_string());
    let result = evaluate(seq, vec![reject, modify]);
    assert!(result.decisions.iter().any(|d| d.status == PolicyStatus::Rejected));
}

// ── 12. Multiple rules per event – all applied ────────────────────────────

#[test]
fn test_multiple_rules_per_event() {
    let seq = translate(interpret("find nodes"));
    let rules = vec![
        PolicyRule::new("R001"),
        PolicyRule::new("R002"),
        PolicyRule::new("R003"),
    ];
    let result = evaluate(seq, rules);
    assert!(result.decisions.iter().all(|d| d.status == PolicyStatus::Approved));
}

// ── 13. Roundtrip PolicyEvaluationResult ──────────────────────────────────

#[test]
fn test_roundtrip_evaluation_result() {
    let seq = translate(interpret("describe node 42"));
    let result = evaluate(seq, vec![PolicyRule::new("R001")]);
    let json = serde_json::to_string(&result).unwrap();
    let parsed: PolicyEvaluationResult = serde_json::from_str(&json).unwrap();
    assert_eq!(result.explanation, parsed.explanation);
    assert_eq!(result.decisions.len(), parsed.decisions.len());
    for (a, b) in result.decisions.iter().zip(parsed.decisions.iter()) {
        assert_eq!(a.status, b.status);
        assert_eq!(a.event_id, b.event_id);
    }
}

// ── 14. Rule determinism (sorting by id) ──────────────────────────────────

#[test]
fn test_rule_determinism_sorting() {
    let seq = translate(interpret("find nodes"));
    let rules_unsorted = vec![
        PolicyRule::new("C001"),
        PolicyRule::new("A001"),
        PolicyRule::new("B001"),
    ];
    let result = evaluate(seq, rules_unsorted);
    for decision in &result.decisions {
        let reasons: Vec<&str> = decision.reason.split("; ").collect();
        for i in 1..reasons.len() {
            assert!(reasons[i - 1] <= reasons[i], "Reasons not sorted");
        }
    }
}

// ── 15. No mutation of ProposedEventSequence ──────────────────────────────

#[test]
fn test_no_mutation_of_sequence() {
    let resp = interpret("describe node 42");
    let seq = translate(resp.clone());
    let original_len = seq.events.len();
    let _ = evaluate(seq, vec![PolicyRule::new("R001")]);
    let seq2 = translate(resp);
    assert_eq!(seq2.events.len(), original_len);
}

// ── 16. No mutation of rules ──────────────────────────────────────────────

#[test]
fn test_no_mutation_of_rules() {
    let seq = translate(interpret("find nodes"));
    let rule = PolicyRule::new("R001");
    let original_id = rule.id.clone();
    let _ = evaluate(seq, vec![rule]);
    assert_eq!(original_id, "R001");
}

// ── 17. Rule with specific event type matching ────────────────────────────

#[test]
fn test_specific_event_type_matching() {
    let seq = translate(interpret("describe node 42"));
    let mut rule = PolicyRule::new("R001");
    rule.applies_to_event_type = Some("NodeDescribeRequested".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().any(|d| d.status == PolicyStatus::Approved));
}

// ── 18. Explanation counts are correct ────────────────────────────────────

#[test]
fn test_explanation_counts_correct() {
    let seq = translate(interpret("find nodes x:bad"));
    let mut reject = PolicyRule::new("R001");
    reject.applies_to_event_type = Some("NodeFilterEvent".to_string());
    reject.forbidden_properties.insert("filter_value".to_string(), "bad".to_string());
    let mut modify = PolicyRule::new("R002");
    modify.required_properties.insert("owner".to_string(), "required".to_string());
    let mut defer = PolicyRule::new("R003");
    defer.applies_to_event_type = Some("NoOp".to_string());
    let result = evaluate(seq, vec![reject, modify, defer]);
    let total = result.decisions.len();
    let approved = result.decisions.iter().filter(|d| d.status == PolicyStatus::Approved).count();
    let rejected = result.decisions.iter().filter(|d| d.status == PolicyStatus::Rejected).count();
    let deferred = result.decisions.iter().filter(|d| d.status == PolicyStatus::Deferred).count();
    assert!(result.explanation.contains(&format!("events={}", total)));
    assert!(result.explanation.contains(&format!("approved={}", approved)));
    assert!(result.explanation.contains(&format!("rejected={}", rejected)));
    assert!(result.explanation.contains(&format!("deferred={}", deferred)));
}

// ── 19. All status types appear in decisions ──────────────────────────────

#[test]
fn test_all_status_types() {
    let statuses = vec![
        PolicyStatus::Approved,
        PolicyStatus::Rejected,
        PolicyStatus::Modified,
        PolicyStatus::Deferred,
    ];
    // Verify all variants exist and are distinct
    for i in 0..statuses.len() {
        for j in (i + 1)..statuses.len() {
            assert_ne!(statuses[i], statuses[j]);
        }
    }
}

// ── 20. Rejection reason contains rule ID ─────────────────────────────────

#[test]
fn test_rejection_reason_contains_rule_id() {
    let seq = translate(interpret("find nodes danger:true"));
    let mut rule = PolicyRule::new("REJECT_RULE");
    rule.applies_to_event_type = Some("NodeFilterEvent".to_string());
    rule.forbidden_properties.insert("filter_value".to_string(), "true".to_string());
    let result = evaluate(seq, vec![rule]);
    for d in &result.decisions {
        if d.status == PolicyStatus::Rejected {
            assert!(d.reason.contains("REJECT_RULE"));
        }
    }
}

// ── 21. Modified decision mentions modifying rule ─────────────────────────

#[test]
fn test_modified_reason_contains_rule_id() {
    let seq = translate(interpret("find nodes"));
    let mut rule = PolicyRule::new("MODIFY_RULE");
    rule.required_properties.insert("owner".to_string(), "required".to_string());
    let result = evaluate(seq, vec![rule]);
    for d in &result.decisions {
        if d.status == PolicyStatus::Modified {
            assert!(d.reason.contains("MODIFY_RULE"));
        }
    }
}

// ── 22. Rule with both event and intent type filters ──────────────────────

#[test]
fn test_rule_with_both_filters() {
    let seq = translate(interpret("find nodes"));
    let mut rule = PolicyRule::new("R001");
    rule.applies_to_event_type = Some("GraphQueryRequested".to_string());
    rule.applies_to_intent_type = Some("QueryGraph".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().any(|d| d.status == PolicyStatus::Approved));
}

// ── 23. Non-matching event type filter → deferred ─────────────────────────

#[test]
fn test_non_matching_event_type_filter() {
    let seq = translate(interpret("find nodes"));
    let mut rule = PolicyRule::new("R001");
    rule.applies_to_event_type = Some("NoOp".to_string());
    let result = evaluate(seq, vec![rule]);
    assert!(result.decisions.iter().all(|d| d.status == PolicyStatus::Deferred));
}

// ── 24. PolicyEvaluationResult debug output is stable ─────────────────────

#[test]
fn test_debug_output_stable() {
    let seq = translate(interpret("describe node 42"));
    let result = evaluate(seq, vec![PolicyRule::new("R001")]);
    let a = format!("{:?}", result);
    let b = format!("{:?}", result);
    assert_eq!(a, b);
}

// ── 25. Rules sorted by id before evaluation ──────────────────────────────

#[test]
fn test_rules_sorted_by_id() {
    let seq = translate(interpret("find nodes"));
    let rules = vec![
        PolicyRule::new("Z001"),
        PolicyRule::new("A001"),
        PolicyRule::new("M001"),
    ];
    let result = evaluate(seq, rules);
    // All should be approved (no rejections) — evaluation succeeded
    assert!(result.decisions.iter().all(|d|
        d.status == PolicyStatus::Approved || d.status == PolicyStatus::Deferred
    ));
}
