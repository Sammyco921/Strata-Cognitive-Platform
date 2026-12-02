//! Sync engine — reconciliation, handshake, segment exchange for D6.

use crate::platform::distributed::conflict::{ConflictResolver, ConflictType};
use crate::platform::distributed::log::{EventLogSegment, SyncCursor};
use crate::platform::distributed::node::NodeId;
use std::collections::BTreeMap;

/// Sync handshake — initiates reconciliation between two nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncHandshake {
    pub node_id: NodeId,
    pub last_known_sequence: u64,
    pub event_log_hash: u64,
}

/// Sync response — reply to a handshake.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncResponse {
    pub node_id: NodeId,
    pub missing_segments: Vec<(u64, u64)>,
    pub latest_sequence: u64,
    pub global_hash: u64,
}

/// Phase of a sync session.
#[derive(Debug, Clone, PartialEq)]
pub enum SyncPhase {
    Idle,
    HandshakeSent,
    HandshakeReceived,
    ResponseSent,
    ResponseReceived,
    Transferring,
    Verifying,
    Complete,
    Failed(String),
}

/// Reconciliation engine.
///
/// Pure, deterministic, stateless (no shared mutable state).
/// All operations are based on event log segments only.
#[derive(Debug, Clone)]
pub struct SyncEngine {
    local_log: Vec<EventLogSegment>,
    #[allow(dead_code)]
    known_cursors: BTreeMap<String, SyncCursor>,
}

impl SyncEngine {
    pub fn new() -> Self {
        SyncEngine {
            local_log: Vec::new(),
            known_cursors: BTreeMap::new(),
        }
    }

    /// Append a segment to the local event log.
    /// Returns Ok(()) if the segment is valid and sequential.
    pub fn append_segment(&mut self, segment: EventLogSegment) -> Result<(), String> {
        if !segment.verify() {
            return Err("Segment hash verification failed".into());
        }

        let expected_start = self.local_log.last().map(|s| s.end_seq + 1).unwrap_or(0);
        if segment.start_seq != expected_start {
            return Err(format!(
                "Non-sequential segment: expected start {}, got {}",
                expected_start, segment.start_seq
            ));
        }

        self.local_log.push(segment);
        Ok(())
    }

    /// Verify all segments in the local log.
    pub fn verify(&self) -> bool {
        self.local_log.iter().all(|s| s.verify())
    }

    /// Get the total event count in the local log.
    pub fn event_count(&self) -> u64 {
        self.local_log.iter().map(|s| s.len() as u64).sum()
    }

    /// Get the last sequence number in the local log.
    pub fn last_sequence(&self) -> u64 {
        if self.local_log.is_empty() {
            0
        } else {
            let last = self.local_log.last().unwrap();
            last.end_seq
        }
    }

    /// Compute the global hash of the entire event log.
    pub fn global_hash(&self) -> u64 {
        let mut h: u64 = 0;
        for segment in &self.local_log {
            h = h.wrapping_mul(0x100000001b3).wrapping_add(segment.segment_hash);
        }
        h
    }

    /// Initiate a handshake from a local cursor position.
    pub fn create_handshake(&self, node_id: &NodeId) -> SyncHandshake {
        SyncHandshake {
            node_id: node_id.clone(),
            last_known_sequence: self.last_sequence(),
            event_log_hash: self.global_hash(),
        }
    }

    /// Process an incoming handshake and produce a response.
    /// Deterministic: same handshake + same local log = same response.
    pub fn process_handshake(&self, handshake: &SyncHandshake) -> SyncResponse {
        let mut missing = Vec::new();

        // A segment is missing to the peer when it carries any event beyond the
        // peer's last known sequence (end_seq is inclusive).
        for seg in &self.local_log {
            if seg.end_seq > handshake.last_known_sequence {
                missing.push((seg.start_seq, seg.end_seq));
            }
        }

        SyncResponse {
            node_id: handshake.node_id.clone(),
            missing_segments: missing,
            latest_sequence: self.last_sequence(),
            global_hash: self.global_hash(),
        }
    }

    /// Diff two sync cursors and return any conflicts.
    /// Pure function — no side effects.
    pub fn diff_cursors(&self, local: &SyncCursor, remote: &SyncCursor) -> Vec<ConflictType> {
        let mut conflicts = Vec::new();

        if remote.last_known_sequence > local.last_known_sequence + 1 {
            conflicts.push(ConflictType::MissingSegment {
                node: remote.node_id.clone(),
                start_seq: local.last_known_sequence + 1,
                end_seq: remote.last_known_sequence,
            });
        }

        if local.event_log_hash != remote.event_log_hash
            && local.last_known_sequence == remote.last_known_sequence
        {
            conflicts.push(ConflictType::DivergentExecution {
                node: remote.node_id.clone(),
                sequence: local.last_known_sequence,
                local_hash: local.event_log_hash,
                remote_hash: remote.event_log_hash,
            });
        }

        conflicts
    }

    /// Reconcile two sync cursors.
    /// Returns the reconciled cursor.
    pub fn reconcile(&self, local: &SyncCursor, remote: &SyncCursor) -> SyncCursor {
        let conflicts = self.diff_cursors(local, remote);

        let mut reconciled = SyncCursor::new(local.node_id.clone());
        reconciled.last_known_sequence = std::cmp::max(local.last_known_sequence, remote.last_known_sequence);
        reconciled.event_log_hash = if remote.last_known_sequence > local.last_known_sequence {
            remote.event_log_hash
        } else {
            local.event_log_hash
        };

        for conflict in &conflicts {
            let resolution = ConflictResolver::resolve(conflict);
            match resolution {
                crate::platform::distributed::conflict::ConflictResolution::HashInvalid { .. } => {
                    // Hash divergence: keep local hash, reject remote
                    reconciled.event_log_hash = local.event_log_hash;
                }
                _ => {}
            }
        }

        reconciled
    }

    /// Extract a segment from the local log for transfer.
    pub fn get_segment(&self, start_seq: u64, end_seq: u64) -> Option<&EventLogSegment> {
        for segment in &self.local_log {
            if segment.start_seq == start_seq && segment.end_seq <= end_seq {
                return Some(segment);
            }
        }
        None
    }

    /// Get number of segments in local log.
    pub fn segment_count(&self) -> usize {
        self.local_log.len()
    }

    /// Get a cursor for the local log.
    pub fn local_cursor(&self, node_id: &NodeId) -> SyncCursor {
        SyncCursor {
            node_id: node_id.clone(),
            last_known_sequence: self.last_sequence(),
            event_log_hash: self.global_hash(),
        }
    }
}

impl Default for SyncEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_segment(node: &NodeId, start: u64, events: Vec<&str>) -> EventLogSegment {
        EventLogSegment::new(
            node.clone(),
            start,
            events.into_iter().map(|s| s.to_string()).collect(),
        )
    }

    #[test]
    fn test_sync_engine_empty() {
        let engine = SyncEngine::new();
        assert_eq!(engine.event_count(), 0);
        assert_eq!(engine.last_sequence(), 0);
        assert_eq!(engine.segment_count(), 0);
    }

    #[test]
    fn test_sync_engine_append_segment() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        let segment = make_segment(&node, 0, vec!["evt1", "evt2"]);
        assert!(engine.append_segment(segment).is_ok());
        assert_eq!(engine.event_count(), 2);
        assert_eq!(engine.last_sequence(), 1);
        assert_eq!(engine.segment_count(), 1);
    }

    #[test]
    fn test_sync_engine_rejects_corrupted_segment() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        let mut segment = make_segment(&node, 0, vec!["evt1"]);
        segment.segment_hash = 0xdead;
        assert!(engine.append_segment(segment).is_err());
        assert_eq!(engine.segment_count(), 0);
    }

    #[test]
    fn test_sync_engine_rejects_non_sequential() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        let seg1 = make_segment(&node, 0, vec!["a"]);
        assert!(engine.append_segment(seg1).is_ok());
        let seg2 = make_segment(&node, 5, vec!["b"]);
        assert!(engine.append_segment(seg2).is_err());
        assert_eq!(engine.segment_count(), 1);
    }

    #[test]
    fn test_sync_engine_create_handshake() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        engine.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();
        let handshake = engine.create_handshake(&NodeId::new("self"));
        assert_eq!(handshake.last_known_sequence, 1);
        assert_eq!(handshake.event_log_hash, engine.global_hash());
    }

    #[test]
    fn test_sync_engine_process_handshake_peer_behind() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        engine.append_segment(make_segment(&node, 0, vec!["a", "b", "c"])).unwrap();
        let handshake = SyncHandshake {
            node_id: NodeId::new("peer"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };
        let response = engine.process_handshake(&handshake);
        // peer has 0, we have events 0..2, so they are missing
        assert!(!response.missing_segments.is_empty());
    }

    #[test]
    fn test_sync_engine_process_handshake_up_to_date() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        engine.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();
        let handshake = SyncHandshake {
            node_id: NodeId::new("peer"),
            last_known_sequence: 1,
            event_log_hash: engine.global_hash(),
        };
        let response = engine.process_handshake(&handshake);
        assert!(response.missing_segments.is_empty());
    }

    #[test]
    fn test_sync_engine_global_hash_deterministic() {
        let mut a = SyncEngine::new();
        let mut b = SyncEngine::new();
        let node = NodeId::new("test");
        a.append_segment(make_segment(&node, 0, vec!["x", "y"])).unwrap();
        b.append_segment(make_segment(&node, 0, vec!["x", "y"])).unwrap();
        assert_eq!(a.global_hash(), b.global_hash());
    }

    #[test]
    fn test_sync_engine_diff_cursors_no_conflict() {
        let engine = SyncEngine::new();
        let local = SyncCursor::new(NodeId::new("local"));
        let remote = SyncCursor::new(NodeId::new("remote"));
        let conflicts = engine.diff_cursors(&local, &remote);
        assert!(conflicts.is_empty());
    }

    #[test]
    fn test_sync_engine_diff_cursors_missing_segment() {
        let engine = SyncEngine::new();
        let mut local = SyncCursor::new(NodeId::new("local"));
        local.last_known_sequence = 5;
        let mut remote = SyncCursor::new(NodeId::new("remote"));
        remote.last_known_sequence = 10;
        let conflicts = engine.diff_cursors(&local, &remote);
        assert!(!conflicts.is_empty());
        assert!(matches!(conflicts[0], ConflictType::MissingSegment { .. }));
    }

    #[test]
    fn test_sync_engine_diff_cursors_divergent() {
        let engine = SyncEngine::new();
        let mut local = SyncCursor::new(NodeId::new("local"));
        local.last_known_sequence = 10;
        local.event_log_hash = 0xabc;
        let mut remote = SyncCursor::new(NodeId::new("remote"));
        remote.last_known_sequence = 10;
        remote.event_log_hash = 0xdef;
        let conflicts = engine.diff_cursors(&local, &remote);
        assert!(!conflicts.is_empty());
        assert!(matches!(conflicts[0], ConflictType::DivergentExecution { .. }));
    }

    #[test]
    fn test_sync_engine_reconcile() {
        let engine = SyncEngine::new();
        let mut local = SyncCursor::new(NodeId::new("local"));
        local.last_known_sequence = 10;
        local.event_log_hash = 0xabc;
        let mut remote = SyncCursor::new(NodeId::new("remote"));
        remote.last_known_sequence = 20;
        remote.event_log_hash = 0xdef;
        let reconciled = engine.reconcile(&local, &remote);
        assert_eq!(reconciled.last_known_sequence, 20);
        assert_eq!(reconciled.event_log_hash, 0xdef);
    }

    #[test]
    fn test_sync_engine_reconcile_divergent() {
        let engine = SyncEngine::new();
        let mut local = SyncCursor::new(NodeId::new("local"));
        local.last_known_sequence = 10;
        local.event_log_hash = 0xabc;
        let mut remote = SyncCursor::new(NodeId::new("remote"));
        remote.last_known_sequence = 10;
        remote.event_log_hash = 0xdef;
        let reconciled = engine.reconcile(&local, &remote);
        // Hash mismatch at same sequence: keep local
        assert_eq!(reconciled.event_log_hash, 0xabc);
    }

    #[test]
    fn test_sync_engine_get_segment() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        engine.append_segment(make_segment(&node, 0, vec!["a", "b", "c"])).unwrap();
        let seg = engine.get_segment(0, 2);
        assert!(seg.is_some());
        assert_eq!(seg.unwrap().len(), 3);
    }

    #[test]
    fn test_sync_engine_get_segment_not_found() {
        let engine = SyncEngine::new();
        let seg = engine.get_segment(99, 100);
        assert!(seg.is_none());
    }

    #[test]
    fn test_sync_engine_local_cursor() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("local");
        engine.append_segment(make_segment(&node, 0, vec!["a"])).unwrap();
        let cursor = engine.local_cursor(&NodeId::new("local"));
        assert_eq!(cursor.last_known_sequence, 0);
        assert_eq!(cursor.event_log_hash, engine.global_hash());
    }

    #[test]
    fn test_sync_engine_full_sync_cycle() {
        let mut local_engine = SyncEngine::new();
        let node = NodeId::new("local");
        local_engine.append_segment(make_segment(&node, 0, vec!["a", "b", "c"])).unwrap();

        // Peer creates a handshake with no events
        let handshake = SyncHandshake {
            node_id: NodeId::new("peer"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };

        // Local processes the handshake — peer is missing [0, 2]
        let response = local_engine.process_handshake(&handshake);
        assert!(!response.missing_segments.is_empty());
        assert_eq!(response.latest_sequence, 2);

        // Local sends missing segments
        for (start, end) in &response.missing_segments {
            let seg = local_engine.get_segment(*start, *end);
            assert!(seg.is_some());
        }
    }

    #[test]
    fn test_sync_engine_100_append_no_drift() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("test");
        let mut total = 0u64;
        for i in 0..100u64 {
            let seg = make_segment(&node, i, vec!["evt"]);
            assert!(engine.append_segment(seg).is_ok());
            total += 1;
            assert_eq!(engine.event_count(), total);
        }
        assert_eq!(engine.segment_count(), 100);
    }

    #[test]
    fn test_sync_handshake_roundtrip() {
        let mut local = SyncEngine::new();
        let node = NodeId::new("local");
        local.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();

        let mut remote = SyncEngine::new();
        remote.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();

        // Both at same state, exchange handshakes
        let local_hs = local.create_handshake(&NodeId::new("local"));
        let remote_hs = remote.create_handshake(&NodeId::new("remote"));

        // Both should report no missing segments
        assert!(local.process_handshake(&remote_hs).missing_segments.is_empty());
        assert!(remote.process_handshake(&local_hs).missing_segments.is_empty());
    }

    // ── D6 Integration Tests ──────────────────────────────────────

    #[test]
    fn test_integration_full_sync_cycle() {
        let mut local = SyncEngine::new();
        let mut remote = SyncEngine::new();
        let node = NodeId::new("shared");

        // Local has events that remote doesn't
        local.append_segment(make_segment(&node, 0, vec!["a", "b", "c"])).unwrap();

        // Remote handshake — knows nothing
        let handshake = SyncHandshake {
            node_id: NodeId::new("remote"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };

        // Local identifies missing segments
        let response = local.process_handshake(&handshake);
        assert!(!response.missing_segments.is_empty());
        assert_eq!(response.latest_sequence, 2);

        // Transfer segments
        for (start, end) in &response.missing_segments {
            let segment = local.get_segment(*start, *end).unwrap();
            assert!(remote.append_segment(segment.clone()).is_ok());
        }

        // Remote is now caught up
        assert_eq!(remote.event_count(), 3);
        assert_eq!(remote.global_hash(), local.global_hash());
    }

    #[test]
    fn test_integration_conflict_during_sync() {
        let mut local = SyncEngine::new();
        let node = NodeId::new("test");
        local.append_segment(make_segment(&node, 0, vec!["x", "y"])).unwrap();

        let local_cursor = local.local_cursor(&NodeId::new("local"));
        let mut remote_cursor = SyncCursor::new(NodeId::new("remote"));
        remote_cursor.last_known_sequence = 1;
        remote_cursor.event_log_hash = 0xdead; // different hash at same sequence

        let conflicts = local.diff_cursors(&local_cursor, &remote_cursor);
        assert!(!conflicts.is_empty());
        assert!(matches!(
            conflicts[0],
            ConflictType::DivergentExecution { .. }
        ));

        let reconciled = local.reconcile(&local_cursor, &remote_cursor);
        // Local hash wins on divergence
        assert_eq!(reconciled.event_log_hash, local_cursor.event_log_hash);
    }

    #[test]
    fn test_integration_corrupted_segment_rejected() {
        let mut local = SyncEngine::new();
        let mut remote = SyncEngine::new();
        let node = NodeId::new("test");

        local.append_segment(make_segment(&node, 0, vec!["valid"])).unwrap();

        let mut corrupted = make_segment(&node, 0, vec!["tampered"]);
        corrupted.segment_hash = 0; // corrupt the hash

        // Remote rejects corrupted segment
        assert!(remote.append_segment(corrupted).is_err());
        assert_eq!(remote.event_count(), 0);

        // Remote accepts valid segment from local
        let valid = local.get_segment(0, 0).unwrap();
        assert!(remote.append_segment(valid.clone()).is_ok());
        assert_eq!(remote.event_count(), 1);
    }

    #[test]
    fn test_integration_multi_segment_reconciliation() {
        let mut local = SyncEngine::new();
        let mut remote = SyncEngine::new();
        let node = NodeId::new("test");

        // Local has 5 segments
        for i in 0..5u64 {
            local.append_segment(make_segment(&node, i, vec!["evt"])).unwrap();
        }

        // Remote has 3 segments
        for i in 0..3u64 {
            remote.append_segment(make_segment(&node, i, vec!["evt"])).unwrap();
        }

        // Remote handshake — knows 3 events
        let handshake = SyncHandshake {
            node_id: NodeId::new("remote"),
            last_known_sequence: 2,
            event_log_hash: remote.global_hash(),
        };

        // Local responds with missing segments [3..4]
        let response = local.process_handshake(&handshake);
        assert!(!response.missing_segments.is_empty());

        // Transfer missing segments to remote
        for (start, end) in &response.missing_segments {
            let segment = local.get_segment(*start, *end).unwrap();
            assert!(remote.append_segment(segment.clone()).is_ok());
        }

        // Remote now matches local
        assert_eq!(remote.event_count(), 5);
        assert_eq!(remote.global_hash(), local.global_hash());
    }

    #[test]
    fn test_integration_offline_reintegration() {
        let mut primary = SyncEngine::new();
        let mut companion = SyncEngine::new();
        let node = NodeId::new("shared");

        // Both start in sync
        primary.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();
        companion.append_segment(make_segment(&node, 0, vec!["a", "b"])).unwrap();
        assert_eq!(primary.global_hash(), companion.global_hash());

        // Companion goes offline, primary adds events (event-based sequences:
        // a,b occupy 0..1, so c starts at 2 and d,e at 3..4).
        primary.append_segment(make_segment(&node, 2, vec!["c"])).unwrap();
        primary.append_segment(make_segment(&node, 3, vec!["d", "e"])).unwrap();

        // Companion comes back online, handshake
        let handshake = companion.create_handshake(&NodeId::new("companion"));
        let response = primary.process_handshake(&handshake);
        assert!(!response.missing_segments.is_empty());

        // Sync missing segments
        for (start, end) in &response.missing_segments {
            let segment = primary.get_segment(*start, *end).unwrap();
            assert!(companion.append_segment(segment.clone()).is_ok());
        }

        // Fully reconciled
        assert_eq!(companion.global_hash(), primary.global_hash());
        assert_eq!(companion.event_count(), 5);
    }

    #[test]
    fn test_integration_no_data_loss_after_sync() {
        let mut node_a = SyncEngine::new();
        let mut node_b = SyncEngine::new();
        let node = NodeId::new("shared");

        // Node A: 10 events
        for i in 0..10u64 {
            let evt = format!("event_{}", i);
            node_a.append_segment(make_segment(&node, i, vec![&evt])).unwrap();
        }

        // Node B: 5 events (different subset)
        for i in 0..5u64 {
            let evt = format!("event_{}", i);
            node_b.append_segment(make_segment(&node, i, vec![&evt])).unwrap();
        }

        // Sync B → A
        let hs_b = node_b.create_handshake(&NodeId::new("node_b"));
        let resp = node_a.process_handshake(&hs_b);
        for (start, end) in &resp.missing_segments {
            let seg = node_a.get_segment(*start, *end).unwrap();
            node_b.append_segment(seg.clone()).unwrap();
        }

        // Full reconciliation — no data loss
        assert_eq!(node_b.event_count(), 10);
        assert_eq!(node_b.global_hash(), node_a.global_hash());
    }

    #[test]
    fn test_integration_non_sequential_segment_rejected_with_data_integrity() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("test");

        engine.append_segment(make_segment(&node, 0, vec!["a"])).unwrap();
        engine.append_segment(make_segment(&node, 1, vec!["b"])).unwrap();

        // Try to insert out-of-order segment
        let bad = make_segment(&node, 5, vec!["c"]);
        assert!(engine.append_segment(bad).is_err());

        // Event count unaffected
        assert_eq!(engine.event_count(), 2);
        assert!(engine.verify());
    }

    #[test]
    fn test_integration_100_segment_stability() {
        let mut engine = SyncEngine::new();
        let node = NodeId::new("stress");

        // Append 100 segments deterministically
        for i in 0..100u64 {
            engine.append_segment(make_segment(&node, i, vec!["x"])).unwrap();
        }
        assert_eq!(engine.segment_count(), 100);
        assert_eq!(engine.event_count(), 100);

        // Hash is stable
        let hash_a = engine.global_hash();
        assert_eq!(engine.global_hash(), hash_a);

        // Verify all segments
        assert!(engine.verify());
    }
}
