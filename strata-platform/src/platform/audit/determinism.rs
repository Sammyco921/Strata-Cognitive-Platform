// Strata Platform — DeterminismAuditEngine
//
// Verifies that the platform produces identical outputs for identical inputs.
// Runs configurable N iterations of any closure and asserts bit-for-bit equality.
//
// ## Usage
// ```ignore
// let audit = DeterminismAuditEngine::new(100);
// audit.verify("system snapshot", || {
//     let mut api = PlatformApi::new();
//     api.create_session("s1");
//     api.run("find nodes");
//     let ex = ExternalApi::from_platform(&api);
//     serde_json::to_string(&ex.get_system_snapshot()).unwrap()
// });
// ```

use std::fmt::Debug;

/// A failed determinism check.
#[derive(Debug, Clone)]
pub struct DeterminismFailure {
    pub label: String,
    pub run: usize,
    pub message: String,
}

/// Result of a determinism audit.
#[derive(Debug, Clone)]
pub enum DeterminismResult {
    Pass,
    Fail(Vec<DeterminismFailure>),
}

impl DeterminismResult {
    pub fn is_pass(&self) -> bool {
        matches!(self, DeterminismResult::Pass)
    }

    pub fn unwrap(self) {
        match self {
            DeterminismResult::Pass => {}
            DeterminismResult::Fail(failures) => {
                panic!(
                    "Determinism audit FAILED with {} failure(s):\n{}",
                    failures.len(),
                    failures
                        .iter()
                        .map(|f| format!("  run {} [{}]: {}", f.run, f.label, f.message))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
            }
        }
    }
}

/// Verifies that a given function produces identical outputs across N runs.
///
/// ## Contract
/// - The function must be a pure computation — no side effects beyond its output
/// - The output must implement `Eq` for comparison
/// - The label is used in failure messages to identify the verifier
///
/// ## Determinism definition
/// Two outputs are "deterministic" iff they are `==` equal (Rust's PartialEq).
/// For structured types, this is bit-for-bit structural equality.
pub struct DeterminismAuditEngine {
    runs: usize,
}

impl DeterminismAuditEngine {
    /// Create a new audit engine that runs `runs` iterations.
    pub fn new(runs: usize) -> Self {
        DeterminismAuditEngine { runs }
    }

    /// Verify that a closure produces identical outputs across all runs.
    ///
    /// The closure captures its environment once and is called N times.
    /// If any run produces a different output from the first run, a failure is recorded.
    ///
    /// ## Panics
    /// Never panics — returns `DeterminismResult::Fail` with details instead.
    pub fn verify<F, T>(&self, label: &str, f: F) -> DeterminismResult
    where
        F: Fn() -> T,
        T: Debug + PartialEq,
    {
        let reference = f();
        let mut failures = Vec::new();

        for run in 1..self.runs {
            let output = f();
            if output != reference {
                failures.push(DeterminismFailure {
                    label: label.to_string(),
                    run,
                    message: format!(
                        "output differs from reference\n  reference: {:?}\n  actual:   {:?}",
                        reference, output
                    ),
                });
            }
        }

        if failures.is_empty() {
            DeterminismResult::Pass
        } else {
            DeterminismResult::Fail(failures)
        }
    }

    /// Verify that a closure producing JSON strings is deterministic.
    ///
    /// Convenience wrapper for serializable types that don't implement PartialEq.
    pub fn verify_json<F>(&self, label: &str, f: F) -> DeterminismResult
    where
        F: Fn() -> String,
    {
        self.verify(label, f)
    }

    /// Returns the number of runs configured for this engine.
    pub fn runs(&self) -> usize {
        self.runs
    }
}

impl Default for DeterminismAuditEngine {
    fn default() -> Self {
        DeterminismAuditEngine::new(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_passes_for_deterministic_function() {
        let audit = DeterminismAuditEngine::new(10);
        let result = audit.verify("constant", || 42);
        assert!(result.is_pass());
    }

    #[test]
    fn test_audit_fails_for_non_deterministic_function() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);

        let audit = DeterminismAuditEngine::new(5);
        let result = audit.verify("counter", || {
            COUNTER.fetch_add(1, Ordering::SeqCst)
        });
        // Should fail because counter changes each run
        assert!(!result.is_pass());
    }

    #[test]
    fn test_audit_string_determinism() {
        let audit = DeterminismAuditEngine::new(10);
        let result = audit.verify("string", || "hello".to_string());
        assert!(result.is_pass());
    }

    #[test]
    fn test_audit_unwrap_panics_on_failure() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER2: AtomicUsize = AtomicUsize::new(0);
        COUNTER2.store(0, Ordering::SeqCst);

        let audit = DeterminismAuditEngine::new(5);
        let result = audit.verify("counter", || COUNTER2.fetch_add(1, Ordering::SeqCst));
        assert!(std::panic::catch_unwind(|| result.unwrap()).is_err());
    }

    #[test]
    fn test_audit_default_runs() {
        let audit = DeterminismAuditEngine::default();
        assert_eq!(audit.runs(), 100);
    }

    #[test]
    fn test_audit_100_run_determinism() {
        let audit = DeterminismAuditEngine::new(100);
        let result = audit.verify("constant_100", || "stable");
        assert!(result.is_pass());
    }
}
