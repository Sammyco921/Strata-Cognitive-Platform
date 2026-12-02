//! Local transport — same-machine communication via memory channel.

use crate::platform::distributed::log::EventLogSegment;
use crate::platform::distributed::node::NodeId;
use crate::platform::distributed::sync::{SyncHandshake, SyncResponse};
use crate::platform::distributed::transport::{Transport, TransportResult};
use std::collections::VecDeque;

/// Local memory-based transport.
/// Messages are queued in-memory, exchanged immediately.
/// No serialization overhead — pure struct passing.
pub struct LocalTransport {
    name: String,
    #[allow(dead_code)]
    local_node: NodeId,
    inbox: VecDeque<TransportResult>,
}

impl LocalTransport {
    pub fn new(local_node: NodeId) -> Self {
        let name = format!("local:{}", local_node.as_str());
        LocalTransport {
            name,
            local_node,
            inbox: VecDeque::new(),
        }
    }

    /// Directly enqueue a result (called by peer transport).
    pub fn enqueue(&mut self, result: TransportResult) {
        self.inbox.push_back(result);
    }
}

impl Transport for LocalTransport {
    fn name(&self) -> &str {
        &self.name
    }

    fn send_handshake(&mut self, _to: &NodeId, _handshake: &SyncHandshake) -> Result<(), String> {
        // Local transport is passive — enqueuing is done by test code or the sync engine
        Ok(())
    }

    fn send_response(&mut self, _to: &NodeId, _response: &SyncResponse) -> Result<(), String> {
        Ok(())
    }

    fn send_segment(&mut self, _to: &NodeId, _segment: &EventLogSegment) -> Result<(), String> {
        Ok(())
    }

    fn receive(&mut self) -> Result<Option<TransportResult>, String> {
        Ok(self.inbox.pop_front())
    }

    fn can_reach(&self, _node_id: &NodeId) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_transport_create() {
        let t = LocalTransport::new(NodeId::new("test"));
        assert!(t.name().contains("test"));
        assert!(t.is_enabled());
    }

    #[test]
    fn test_local_transport_enqueue_dequeue() {
        let mut t = LocalTransport::new(NodeId::new("test"));
        t.enqueue(TransportResult::Accepted);
        let result = t.receive().unwrap();
        assert_eq!(result, Some(TransportResult::Accepted));
    }

    #[test]
    fn test_local_transport_empty_inbox() {
        let mut t = LocalTransport::new(NodeId::new("test"));
        let result = t.receive().unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_local_transport_fifo_order() {
        let mut t = LocalTransport::new(NodeId::new("test"));
        t.enqueue(TransportResult::Accepted);
        t.enqueue(TransportResult::Rejected("no".into()));
        assert_eq!(t.receive().unwrap(), Some(TransportResult::Accepted));
        assert_eq!(t.receive().unwrap(), Some(TransportResult::Rejected("no".into())));
        assert_eq!(t.receive().unwrap(), None);
    }

    #[test]
    fn test_local_transport_can_reach() {
        let t = LocalTransport::new(NodeId::new("test"));
        assert!(t.can_reach(&NodeId::new("anyone")));
    }
}
