//! IPC transport — OS-level bridge for D5 integration.
//!
//! Currently a stub. Will connect to D5 Agent Layer when activated.
//! Enabled by default but cannot establish connections without D5 runtime.

use crate::platform::distributed::log::EventLogSegment;
use crate::platform::distributed::node::NodeId;
use crate::platform::distributed::sync::{SyncHandshake, SyncResponse};
use crate::platform::distributed::transport::{Transport, TransportResult};

/// IPC transport stub.
///
/// Registers as available but returns Unsupported on any operation.
/// Full implementation requires D5 Agent Layer IPC primitives.
pub struct IpcTransport {
    name: String,
    #[allow(dead_code)]
    local_node: NodeId,
    enabled: bool,
}

impl IpcTransport {
    pub fn new(local_node: NodeId) -> Self {
        let name = format!("ipc:{}", local_node.as_str());
        IpcTransport {
            name,
            local_node,
            enabled: true,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

impl Transport for IpcTransport {
    fn name(&self) -> &str {
        &self.name
    }

    fn send_handshake(&mut self, _to: &NodeId, _handshake: &SyncHandshake) -> Result<(), String> {
        Err("IPC transport not yet connected to D5 runtime".into())
    }

    fn send_response(&mut self, _to: &NodeId, _response: &SyncResponse) -> Result<(), String> {
        Err("IPC transport not yet connected to D5 runtime".into())
    }

    fn send_segment(&mut self, _to: &NodeId, _segment: &EventLogSegment) -> Result<(), String> {
        Err("IPC transport not yet connected to D5 runtime".into())
    }

    fn receive(&mut self) -> Result<Option<TransportResult>, String> {
        Ok(None)
    }

    fn can_reach(&self, _node_id: &NodeId) -> bool {
        false
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ipc_transport_create() {
        let t = IpcTransport::new(NodeId::new("test"));
        assert!(t.name().contains("ipc"));
        assert!(t.is_enabled());
        assert!(!t.can_reach(&NodeId::new("any")));
    }

    #[test]
    fn test_ipc_transport_operations_fail() {
        let mut t = IpcTransport::new(NodeId::new("test"));
        let handshake = SyncHandshake {
            node_id: NodeId::new("other"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };
        assert!(t.send_handshake(&NodeId::new("other"), &handshake).is_err());
        assert!(t.receive().unwrap().is_none());
    }

    #[test]
    fn test_ipc_transport_disable() {
        let mut t = IpcTransport::new(NodeId::new("test"));
        t.set_enabled(false);
        assert!(!t.is_enabled());
    }
}
