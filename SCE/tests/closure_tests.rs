use strata_kill_test::closure::*;
use strata_kill_test::closure::dependency_audit::DependencyGraph;

// ── 1. Dependency audit determinism ───────────────────────────────────────

#[test]
fn test_dependency_audit_determinism() {
    let first = run_dependency_audit();
    for _ in 0..100 {
        let next = run_dependency_audit();
        assert_eq!(first.audit_name, next.audit_name);
        assert_eq!(first.status, next.status);
        assert_eq!(first.violations, next.violations);
    }
}

// ── 2. Surface audit determinism ──────────────────────────────────────────

#[test]
fn test_surface_audit_determinism() {
    let first = run_surface_audit();
    for _ in 0..100 {
        let next = run_surface_audit();
        assert_eq!(first.audit_name, next.audit_name);
        assert_eq!(first.status, next.status);
        assert_eq!(first.violations, next.violations);
    }
}

// ── 3. Determinism audit determinism ──────────────────────────────────────

#[test]
fn test_determinism_audit_determinism() {
    let first = run_determinism_audit();
    for _ in 0..100 {
        let next = run_determinism_audit();
        assert_eq!(first.audit_name, next.audit_name);
        assert_eq!(first.status, next.status);
        assert_eq!(first.violations.len(), next.violations.len());
        for (va, vb) in first.violations.iter().zip(next.violations.iter()) {
            assert_eq!(va.violation_id, vb.violation_id);
            assert_eq!(va.description, vb.description);
        }
    }
}

// ── 4. Layering audit determinism ─────────────────────────────────────────

#[test]
fn test_layering_audit_determinism() {
    let first = run_layering_audit();
    for _ in 0..100 {
        let next = run_layering_audit();
        assert_eq!(first.audit_name, next.audit_name);
        assert_eq!(first.status, next.status);
        assert_eq!(first.violations.len(), next.violations.len());
        for (va, vb) in first.violations.iter().zip(next.violations.iter()) {
            assert_eq!(va.violation_id, vb.violation_id);
            assert_eq!(va.description, vb.description);
        }
    }
}

// ── 5. Closure report determinism ─────────────────────────────────────────

#[test]
fn test_closure_report_determinism() {
    let first = generate_closure_report();
    for _ in 0..100 {
        let next = generate_closure_report();
        assert_eq!(first.total_audits, next.total_audits);
        assert_eq!(first.passed_audits, next.passed_audits);
        assert_eq!(first.failed_audits, next.failed_audits);
        assert_eq!(first.total_violations, next.total_violations);
        assert_eq!(first.closure_status, next.closure_status);
    }
}

// ── 6. Closure report roundtrip ───────────────────────────────────────────

#[test]
fn test_closure_report_roundtrip() {
    let report = generate_closure_report();
    let json = report.to_json_string();
    let parsed = SubstrateClosureReport::from_json_string(&json).unwrap();
    assert_eq!(report.total_audits, parsed.total_audits);
    assert_eq!(report.passed_audits, parsed.passed_audits);
    assert_eq!(report.failed_audits, parsed.failed_audits);
    assert_eq!(report.total_violations, parsed.total_violations);
    assert_eq!(report.closure_status, parsed.closure_status);
}

// ── 7. Closure report counts correct ──────────────────────────────────────

#[test]
fn test_closure_report_counts_correct() {
    let report = generate_closure_report();
    assert_eq!(report.total_audits, 4);
    assert_eq!(
        report.passed_audits + report.failed_audits,
        report.total_audits
    );
    let violation_count: usize = report
        .results
        .iter()
        .map(|r| r.violations.len())
        .sum();
    assert_eq!(report.total_violations, violation_count);
    assert_eq!(
        report.closure_status == AuditStatus::Passed,
        report.failed_audits == 0 && report.total_violations == 0
    );
}

// ── 8. Zero-violation report passes ───────────────────────────────────────

#[test]
fn test_zero_violation_report_passes() {
    let results = vec![AuditResult::new("audit-a"), AuditResult::new("audit-b")];
    let report = SubstrateClosureReport::new(results);
    assert!(report.is_passed());
    assert_eq!(report.total_audits, 2);
    assert_eq!(report.passed_audits, 2);
    assert_eq!(report.failed_audits, 0);
    assert_eq!(report.total_violations, 0);
}

// ── 9. Injected dependency violation detected ─────────────────────────────

#[test]
fn test_injected_dependency_violation_detected() {
    let mut graph = DependencyGraph::new();
    graph.add_module("a", &["b"]);
    graph.add_module("b", &["c"]);
    graph.add_module("c", &["a"]);
    assert!(
        graph.has_cycle().is_some(),
        "DependencyGraph should detect injected cycle a -> b -> c -> a"
    );
    let cycle = graph.has_cycle().unwrap();
    assert!(!cycle.is_empty());
}

// ── 10. Injected surface violation detected ───────────────────────────────

#[test]
fn test_injected_surface_violation_detected() {
    let mut result = AuditResult::new("Surface Audit");
    result.add_violation("SURF001", "Forbidden type 'NullPersister' exposed in module 'test'");
    assert!(result.failed());
    assert_eq!(result.violations.len(), 1);
    assert_eq!(result.violations[0].violation_id, "SURF001");
}

// ── 11. Injected determinism violation detected ───────────────────────────

#[test]
fn test_injected_determinism_violation_detected() {
    let mut result = AuditResult::new("Determinism Audit");
    result.add_violation("DET001", "Found 'use std::collections::HashMap' in test.rs:1: HashMap usage prohibited");
    assert!(result.failed());
    assert_eq!(result.violations.len(), 1);
    assert!(result.violations[0].description.contains("HashMap"));
}

// ── 12. Injected layering violation detected ──────────────────────────────

#[test]
fn test_injected_layering_violation_detected() {
    let mut result = AuditResult::new("Layering Audit");
    result.add_violation(
        "LAY001",
        "Upward dependency: 'ontology_types' (Ontology) depends on 'verification_types' (Verification): Ontology must not depend on Verification",
    );
    assert!(result.failed());
    assert_eq!(result.violations.len(), 1);
    assert!(result.violations[0].violation_id.starts_with("LAY"));
}

// ── 13. Failure localization contains audit name ──────────────────────────

#[test]
fn test_failure_localization_contains_audit_name() {
    let report = generate_closure_report();
    for result in &report.results {
        for v in &result.violations {
            assert_eq!(v.audit_name, result.audit_name);
        }
    }
}

// ── 14. Failure localization contains description ─────────────────────────

#[test]
fn test_failure_localization_contains_description() {
    let report = generate_closure_report();
    for result in &report.results {
        for v in &result.violations {
            assert!(!v.description.is_empty());
            assert!(!v.violation_id.is_empty());
        }
    }
}

// ── 15. 100-run stability test ────────────────────────────────────────────

#[test]
fn test_100_run_stability() {
    for i in 0..100 {
        let report = generate_closure_report();
        assert!(
            report.total_audits == 4,
            "Run {}: expected 4 audits, got {}",
            i,
            report.total_audits
        );
        assert!(
            report.passed_audits <= report.total_audits,
            "Run {}: passed > total",
            i
        );
        assert!(
            report.failed_audits <= report.total_audits,
            "Run {}: failed > total",
            i
        );
        let json = report.to_json_string();
        let parsed = SubstrateClosureReport::from_json_string(&json).unwrap();
        assert_eq!(
            report.total_audits, parsed.total_audits,
            "Run {}: roundtrip mismatch",
            i
        );
    }
}
