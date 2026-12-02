//! Deterministic conflict resolver for D6 synchronization.
//!
//! Rules (NON-NEGOTIABLE):
//! - Most-restrictive-wins for permission conflicts
//! - Lower-sequence-wins for ordering conflicts
//! - Hash-match-required for divergent execution
//! - No heuristics, no AI, no subjective judgment

use crate::platform::distributed::log::EventLogSegment;
use crate::platform::distributed::node::NodeId;

/// Types of conflicts detected during sync.
#[derive(Debug, Clone, PartialEq)]
pub enum ConflictType {
    /// Two permissions disagree.
    PermissionMismatch { node: NodeId, action: String, local: String, remote: String },
    /// Sequence gap detected.
    OrderingConflict { node: NodeId, local_seq: u64, remote_seq: u64 },
    /// A needed segment is missing.
    MissingSegment { node: NodeId, start_seq: u64, end_seq: u64 },
    /// Same event but hashes diverge.
    DivergentExecution { node: NodeId, sequence: u64, local_hash: u64, remote_hash: u64 },
}

/// The resolution for a detected conflict.
#[derive(Debug, Clone, PartialEq)]
pub enum ConflictResolution {
    PermissionState { action: String, resolved_state: String },
    OrderingAccepted { resolved_seq: u64 },
    SegmentRequested { start_seq: u64, end_seq: u64 },
    HashInvalid { sequence: u64 },
    NoConflict,
}

/// Deterministic conflict resolver.
///
/// Same conflicts always produce same resolutions.
/// Pure — no external state, no randomness.
#[derive(Debug, Clone)]
pub struct ConflictResolver;

impl ConflictResolver {
    /// Resolve a permission mismatch: most-restrictive-wins.
    pub fn resolve_permission(local: &str, remote: &str) -> String {
        match (local, remote) {
            ("denied", _) | (_, "denied") => "denied".to_string(),
            ("pending", _) | (_, "pending") => "pending".to_string(),
            ("granted", "granted") => "granted".to_string(),
            _ => "denied".to_string(),
        }
    }

    /// Resolve an ordering conflict: lower-sequence-wins.
    /// The lower sequence number is always accepted as the canonical order.
    pub fn resolve_ordering(local_seq: u64, remote_seq: u64) -> u64 {
        std::cmp::min(local_seq, remote_seq)
    }

    /// Verify a segment hash matches.
    /// Returns true only if computed hash equals stored hash.
    pub fn verify_segment(segment: &EventLogSegment) -> bool {
        segment.verify()
    }

    /// Resolve a conflict by type.
    pub fn resolve(conflict: &ConflictType) -> ConflictResolution {
        match conflict {
            ConflictType::PermissionMismatch { action, local, remote, .. } => {
                ConflictResolution::PermissionState {
                    action: action.clone(),
                    resolved_state: Self::resolve_permission(local, remote),
                }
            }
            ConflictType::OrderingConflict { local_seq, remote_seq, .. } => {
                ConflictResolution::OrderingAccepted {
                    resolved_seq: Self::resolve_ordering(*local_seq, *remote_seq),
                }
            }
            ConflictType::MissingSegment { start_seq, end_seq, .. } => {
                ConflictResolution::SegmentRequested {
                    start_seq: *start_seq,
                    end_seq: *end_seq,
                }
            }
            ConflictType::DivergentExecution { sequence, .. } => {
                ConflictResolution::HashInvalid {
                    sequence: *sequence,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permission_most_restrictive_wins() {
        assert_eq!(ConflictResolver::resolve_permission("granted", "denied"), "denied");
        assert_eq!(ConflictResolver::resolve_permission("denied", "granted"), "denied");
        assert_eq!(ConflictResolver::resolve_permission("granted", "granted"), "granted");
        assert_eq!(ConflictResolver::resolve_permission("pending", "granted"), "pending");
        assert_eq!(ConflictResolver::resolve_permission("denied", "pending"), "denied");
    }

    #[test]
    fn test_ordering_lower_sequence_wins() {
        assert_eq!(ConflictResolver::resolve_ordering(5, 10), 5);
        assert_eq!(ConflictResolver::resolve_ordering(100, 99), 99);
        assert_eq!(ConflictResolver::resolve_ordering(42, 42), 42);
    }

    #[test]
    fn test_verify_segment_valid() {
        let node = NodeId::new("test");
        let segment = EventLogSegment::new(node, 0, vec!["evt".into()]);
        assert!(ConflictResolver::verify_segment(&segment));
    }

    #[test]
    fn test_verify_segment_corrupted() {
        let node = NodeId::new("test");
        let mut segment = EventLogSegment::new(node, 0, vec!["evt".into()]);
        segment.segment_hash = 0;
        assert!(!ConflictResolver::verify_segment(&segment));
    }

    #[test]
    fn test_resolve_permission_conflict() {
        let conflict = ConflictType::PermissionMismatch {
            node: NodeId::new("n1"),
            action: "read".into(),
            local: "granted".into(),
            remote: "denied".into(),
        };
        let resolution = ConflictResolver::resolve(&conflict);
        match resolution {
            ConflictResolution::PermissionState { action, resolved_state } => {
                assert_eq!(action, "read");
                assert_eq!(resolved_state, "denied");
            }
            _ => panic!("expected PermissionState resolution"),
        }
    }

    #[test]
    fn test_resolve_ordering_conflict() {
        let conflict = ConflictType::OrderingConflict {
            node: NodeId::new("n1"),
            local_seq: 10,
            remote_seq: 5,
        };
        let resolution = ConflictResolver::resolve(&conflict);
        match resolution {
            ConflictResolution::OrderingAccepted { resolved_seq } => {
                assert_eq!(resolved_seq, 5);
            }
            _ => panic!("expected OrderingAccepted resolution"),
        }
    }

    #[test]
    fn test_resolve_missing_segment() {
        let conflict = ConflictType::MissingSegment {
            node: NodeId::new("n1"),
            start_seq: 10,
            end_seq: 20,
        };
        let resolution = ConflictResolver::resolve(&conflict);
        match resolution {
            ConflictResolution::SegmentRequested { start_seq, end_seq } => {
                assert_eq!(start_seq, 10);
                assert_eq!(end_seq, 20);
            }
            _ => panic!("expected SegmentRequested resolution"),
        }
    }

    #[test]
    fn test_resolve_divergent_execution() {
        let conflict = ConflictType::DivergentExecution {
            node: NodeId::new("n1"),
            sequence: 42,
            local_hash: 0xabc,
            remote_hash: 0xdef,
        };
        let resolution = ConflictResolver::resolve(&conflict);
        match resolution {
            ConflictResolution::HashInvalid { sequence } => {
                assert_eq!(sequence, 42);
            }
            _ => panic!("expected HashInvalid resolution"),
        }
    }

    #[test]
    fn test_permission_matrix_all_combinations() {
        let states = vec!["granted", "pending", "denied"];
        for local in &states {
            for remote in &states {
                let result = ConflictResolver::resolve_permission(local, remote);
                if local == &"denied" || remote == &"denied" {
                    assert_eq!(result, "denied");
                } else if local == &"pending" || remote == &"pending" {
                    assert_eq!(result, "pending");
                } else {
                    assert_eq!(result, "granted");
                }
            }
        }
    }
}
