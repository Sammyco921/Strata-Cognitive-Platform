use serde::{Deserialize, Serialize};

use crate::cognition::trace::types::TraceRecord;
use crate::cli::runner::CliRunner;

/// A single field-level difference between an original trace and its replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDiff {
    pub path: String,
    pub expected: String,
    pub actual: String,
}

/// Result of verifying that a trace replays reproducibly.
///
/// `reproducible` is true when the replayed trace is byte-identical to the
/// original across every compared stage. `field_diffs` is empty in that case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayDiff {
    pub trace_id: String,
    pub reproducible: bool,
    pub field_diffs: Vec<FieldDiff>,
}

impl ReplayDiff {
    pub fn reproducible(trace_id: &str) -> Self {
        ReplayDiff {
            trace_id: trace_id.to_string(),
            reproducible: true,
            field_diffs: Vec::new(),
        }
    }
}

fn push_diff(diffs: &mut Vec<FieldDiff>, path: &str, expected: &str, actual: &str) {
    if expected != actual {
        diffs.push(FieldDiff {
            path: path.to_string(),
            expected: expected.to_string(),
            actual: actual.to_string(),
        });
    }
}

/// Compare two trace records stage-by-stage, producing a deterministic diff.
pub fn diff_trace_records(expected: &TraceRecord, actual: &TraceRecord) -> ReplayDiff {
    let mut diffs = Vec::new();

    push_diff(&mut diffs, "trace_id", &expected.trace_id, &actual.trace_id);
    push_diff(&mut diffs, "raw_input", &expected.raw_input, &actual.raw_input);

    push_diff(
        &mut diffs,
        "semantic_response.explanation",
        &expected.semantic_response.explanation,
        &actual.semantic_response.explanation,
    );

    push_diff(
        &mut diffs,
        "proposed_sequence.events.len",
        &expected.proposed_sequence.events.len().to_string(),
        &actual.proposed_sequence.events.len().to_string(),
    );

    push_diff(
        &mut diffs,
        "policy_result.decisions.len",
        &expected.policy_result.decisions.len().to_string(),
        &actual.policy_result.decisions.len().to_string(),
    );

    push_diff(
        &mut diffs,
        "execution_plan.commands.len",
        &expected.execution_plan.commands.len().to_string(),
        &actual.execution_plan.commands.len().to_string(),
    );

    push_diff(
        &mut diffs,
        "execution_result.results.len",
        &expected.execution_result.results.len().to_string(),
        &actual.execution_result.results.len().to_string(),
    );

    // Full-record JSON comparison as a final backstop (deterministic ordering).
    let expected_json = serde_json::to_string(expected).unwrap_or_default();
    let actual_json = serde_json::to_string(actual).unwrap_or_default();
    push_diff(&mut diffs, "record_json", &expected_json, &actual_json);

    ReplayDiff {
        trace_id: expected.trace_id.clone(),
        reproducible: diffs.is_empty(),
        field_diffs: diffs,
    }
}

/// Re-run a trace through the kernel and verify it reproduces exactly.
pub fn verify_trace(original: &TraceRecord) -> ReplayDiff {
    let (replayed, _matches) = CliRunner::replay(original);
    let actual = &replayed.trace_record;
    diff_trace_records(original, actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::runner::CliRunner;

    #[test]
    fn test_identical_trace_is_reproducible() {
        let output = CliRunner::run("find nodes");
        let diff = verify_trace(&output.trace_record);
        assert!(diff.reproducible);
        assert!(diff.field_diffs.is_empty());
    }

    #[test]
    fn test_mutated_input_diverges() {
        let output = CliRunner::run("find nodes");
        let mut original = output.trace_record.clone();
        // Replay re-derives every stage from `raw_input`, so tampering with a
        // derived field (not the seed input) is what verification must catch.
        original.semantic_response.explanation = "tampered explanation".to_string();
        let diff = verify_trace(&original);
        assert!(!diff.reproducible);
        assert!(diff
            .field_diffs
            .iter()
            .any(|d| d.path == "semantic_response.explanation"));
    }

    #[test]
    fn test_diff_is_deterministic_100_runs() {
        let output = CliRunner::run("describe node 42");
        let original = output.trace_record.clone();
        let first = verify_trace(&original);
        for _ in 0..100 {
            let next = verify_trace(&original);
            assert_eq!(first, next);
        }
    }

    #[test]
    fn test_replay_diff_serialization_roundtrip() {
        let output = CliRunner::run("find nodes");
        let diff = verify_trace(&output.trace_record);
        let json = serde_json::to_string(&diff).unwrap();
        let parsed: ReplayDiff = serde_json::from_str(&json).unwrap();
        assert_eq!(diff, parsed);
    }

    #[test]
    fn test_diff_reports_expected_and_actual() {
        let output = CliRunner::run("find nodes");
        let mut original = output.trace_record.clone();
        original.trace_id = "int_deadbeef".to_string();
        let diff = verify_trace(&original);
        let td = diff.field_diffs.iter().find(|d| d.path == "trace_id").unwrap();
        assert_eq!(td.expected, "int_deadbeef");
        assert!(!td.actual.is_empty());
    }
}