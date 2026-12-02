//! Transport abstraction for D6 inter-node communication.
//!
//! Three transport kinds:
//! - Local: same-machine, memory channel
//! - IPC: OS-level bridge (D5 integration, stubbed for now)
//! - Remote: network transport, disabled by default

pub mod ipc;
pub mod local;
pub mod remote;

use crate::platform::distributed::log::EventLogSegment;
use crate::platform::distributed::node::NodeId;
use crate::platform::distributed::sync::{SyncHandshake, SyncResponse};

/// Result of a transport operation.
#[derive(Debug, Clone, PartialEq)]
pub enum TransportResult {
    HandshakeReceived(SyncHandshake),
    ResponseReceived(SyncResponse),
    SegmentReceived(EventLogSegment),
    Accepted,
    Rejected(String),
}

/// Transport abstraction — MUST NOT assume always-connected.
pub trait Transport: Send {
    /// Unique identifier for this transport.
    fn name(&self) -> &str;

    /// Send a sync handshake to a peer.
    fn send_handshake(&mut self, to: &NodeId, handshake: &SyncHandshake) -> Result<(), String>;

    /// Send a sync response to a peer.
    fn send_response(&mut self, to: &NodeId, response: &SyncResponse) -> Result<(), String>;

    /// Send an event log segment to a peer.
    fn send_segment(&mut self, to: &NodeId, segment: &EventLogSegment) -> Result<(), String>;

    /// Receive the next message (non-blocking).
    fn receive(&mut self) -> Result<Option<TransportResult>, String>;

    /// Whether this transport can reach the given peer.
    fn can_reach(&self, node_id: &NodeId) -> bool;

    /// Whether this transport is enabled.
    fn is_enabled(&self) -> bool {
        true
    }
}
