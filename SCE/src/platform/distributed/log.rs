//! Event log segments — immutable transfer units for D6 sync.

use crate::platform::distributed::node::NodeId;

/// An immutable segment of event log for transfer between nodes.
///
/// Properties:
/// - Immutable after creation
/// - Replayable independently
/// - Transferable between nodes
/// - Verified before merge
#[derive(Debug, Clone, PartialEq)]
pub struct EventLogSegment {
    pub node_id: NodeId,
    pub start_seq: u64,
    pub end_seq: u64,
    pub events: Vec<String>,
    pub segment_hash: u64,
}

impl EventLogSegment {
    /// Create a new event log segment with computed hash.
    pub fn new(node_id: NodeId, start_seq: u64, events: Vec<String>) -> Self {
        let end_seq = if events.is_empty() {
            start_seq.wrapping_sub(1)
        } else {
            start_seq + events.len() as u64 - 1
        };
        let segment_hash = compute_hash(&node_id, start_seq, end_seq, &events);
        EventLogSegment {
            node_id,
            start_seq,
            end_seq,
            events,
            segment_hash,
        }
    }

    /// Verify segment integrity by recomputing hash.
    pub fn verify(&self) -> bool {
        let expected = compute_hash(&self.node_id, self.start_seq, self.end_seq, &self.events);
        self.segment_hash == expected
    }

    /// Number of events in this segment.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether this segment is empty.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// Deterministic hash computation for a segment.
/// Same inputs always produce the same hash.
fn compute_hash(node_id: &NodeId, start: u64, end: u64, events: &[String]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in node_id.as_str().bytes() {
        h = h.wrapping_mul(0x100000001b3).wrapping_add(b as u64);
    }
    h = h.wrapping_mul(0x100000001b3).wrapping_add(start);
    h = h.wrapping_mul(0x100000001b3).wrapping_add(end);
    for event in events {
        for b in event.bytes() {
            h = h.wrapping_mul(0x100000001b3).wrapping_add(b as u64);
        }
    }
    h
}

/// Sync cursor — what a node knows about another node's log.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncCursor {
    pub node_id: NodeId,
    pub last_known_sequence: u64,
    pub event_log_hash: u64,
}

impl SyncCursor {
    pub fn new(node_id: NodeId) -> Self {
        SyncCursor {
            node_id,
            last_known_sequence: 0,
            event_log_hash: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_log_segment_create() {
        let node = NodeId::new("test-node");
        let events = vec!["event1".into(), "event2".into()];
        let segment = EventLogSegment::new(node.clone(), 0, events);
        assert_eq!(segment.start_seq, 0);
        assert_eq!(segment.end_seq, 1);
        assert_eq!(segment.len(), 2);
        assert_eq!(segment.node_id, node);
    }

    #[test]
    fn test_event_log_segment_verify_valid() {
        let node = NodeId::new("test-node");
        let events = vec!["event1".into(), "event2".into()];
        let segment = EventLogSegment::new(node, 0, events);
        assert!(segment.verify());
    }

    #[test]
    fn test_event_log_segment_verify_invalid() {
        let node = NodeId::new("test-node");
        let events = vec!["event1".into()];
        let mut segment = EventLogSegment::new(node, 0, events);
        segment.segment_hash = 0xdeadbeef;
        assert!(!segment.verify());
    }

    #[test]
    fn test_hash_deterministic() {
        let node = NodeId::new("test");
        let events = vec!["a".into(), "b".into()];
        let a = EventLogSegment::new(node.clone(), 0, events.clone());
        let b = EventLogSegment::new(node, 0, events);
        assert_eq!(a.segment_hash, b.segment_hash);
    }

    #[test]
    fn test_hash_100_runs_identical() {
        let node = NodeId::new("stable");
        let events = vec!["x".into(), "y".into(), "z".into()];
        let first = EventLogSegment::new(node.clone(), 0, events.clone());
        for _ in 0..100 {
            let seg = EventLogSegment::new(node.clone(), 0, events.clone());
            assert_eq!(seg.segment_hash, first.segment_hash);
        }
    }

    #[test]
    fn test_hash_differs_for_different_events() {
        let node = NodeId::new("test");
        let events_a = vec!["a".into()];
        let events_b = vec!["b".into()];
        let a = EventLogSegment::new(node.clone(), 0, events_a);
        let b = EventLogSegment::new(node, 0, events_b);
        assert_ne!(a.segment_hash, b.segment_hash);
    }

    #[test]
    fn test_sync_cursor_create() {
        let cursor = SyncCursor::new(NodeId::new("remote"));
        assert_eq!(cursor.last_known_sequence, 0);
        assert_eq!(cursor.event_log_hash, 0);
    }

    #[test]
    fn test_empty_segment() {
        let node = NodeId::new("empty");
        let segment = EventLogSegment::new(node, 0, vec![]);
        assert!(segment.is_empty());
        assert_eq!(segment.len(), 0);
        assert!(segment.verify());
    }
}
