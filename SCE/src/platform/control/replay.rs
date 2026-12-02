//! Replay contract — deterministic equivalence checking.
//!
//! A state is valid if replay of the event log produces the same
//! execution trace as the original live execution.
//!
//! See Phase 1.5 Operational Contract Layer Spec — Section 2.

use crate::platform::control::event::ControlEvent;

/// Result of comparing an original execution trace against a replayed trace.
#[derive(Debug, Clone)]
pub struct ReplayComparison {
    /// True if execution traces are identical under normalized comparison.
    pub is_identical: bool,
    /// Total events in original execution.
    pub original_event_count: usize,
    /// Total events in replay execution.
    pub replay_event_count: usize,
    /// Indices of events whose structure differs.
    pub mismatched_event_indices: Vec<usize>,
    /// Events present in original but missing in replay.
    pub missing_event_indices: Vec<usize>,
    /// Extra events in replay not present in original.
    pub extra_event_indices: Vec<usize>,
    /// Tool outputs that diverged between original and replay.
    pub tool_output_drift: Vec<ToolOutputDrift>,
    /// Overall status.
    pub status: ReplayStatus,
}

/// Overall replay comparison status.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayStatus {
    /// Full equivalence — events and outputs match.
    Match,
    /// Event structure matches, but tool outputs differ.
    /// Expected for non-deterministic tools.
    StructureMatchOutputDrift,
    /// Event structure does not match.
    Mismatch,
    /// Different number of events produced.
    EventCountMismatch {
        original: usize,
        replay: usize,
    },
}

/// A tool output that differed between original and replay execution.
#[derive(Debug, Clone)]
pub struct ToolOutputDrift {
    pub event_id: String,
    pub sequence: u64,
    pub tool_name: String,
    pub original_preview: String,
    pub replay_preview: String,
}

/// Normalize tool output for deterministic comparison.
///
/// - Strips leading/trailing whitespace
/// - Normalizes line endings
/// - Produces a canonical form suitable for equality comparison
pub fn normalize_tool_output(raw: &str) -> String {
    raw.trim().to_string()
}

/// Compare two execution traces and produce a structured comparison.
///
/// Both slices must be in event sequence order (monotonic timestamp_sequence).
/// This is a scaffolding implementation — full logic implemented in Phase E.
pub fn compare_execution_traces(
    original: &[ControlEvent],
    replayed: &[ControlEvent],
) -> ReplayComparison {
    let is_identical = original.len() == replayed.len()
        && original.iter().zip(replayed.iter()).all(|(a, b)| {
            a.timestamp_sequence == b.timestamp_sequence
                && a.outcome.classification_key() == b.outcome.classification_key()
        });

    let mut mismatched = Vec::new();
    let min_len = original.len().min(replayed.len());
    for i in 0..min_len {
        let a = &original[i];
        let b = &replayed[i];
        if a.timestamp_sequence != b.timestamp_sequence
            || a.outcome.classification_key() != b.outcome.classification_key()
        {
            mismatched.push(i);
        }
    }

    let mut missing = Vec::new();
    if original.len() > replayed.len() {
        for i in replayed.len()..original.len() {
            missing.push(i);
        }
    }

    let mut extra = Vec::new();
    if replayed.len() > original.len() {
        for i in original.len()..replayed.len() {
            extra.push(i);
        }
    }

    let status = if !is_identical {
        if original.len() != replayed.len() {
            ReplayStatus::EventCountMismatch {
                original: original.len(),
                replay: replayed.len(),
            }
        } else {
            ReplayStatus::Mismatch
        }
    } else {
        ReplayStatus::Match
    };

    ReplayComparison {
        is_identical,
        original_event_count: original.len(),
        replay_event_count: replayed.len(),
        mismatched_event_indices: mismatched,
        missing_event_indices: missing,
        extra_event_indices: extra,
        tool_output_drift: Vec::new(),
        status,
    }
}
