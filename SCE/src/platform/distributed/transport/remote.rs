//! Remote transport — network-based communication.
//!
//! DISABLED BY DEFAULT. This is a security and architecture decision.
//! Remote network access must be explicitly opted into.
//! All operations return "remote transport disabled" unless enabled.

use crate::platform::distributed::log::EventLogSegment;
use crate::platform::distributed::node::NodeId;
use crate::platform::distributed::sync::{SyncHandshake, SyncResponse};
use crate::platform::distributed::transport::{Transport, TransportResult};

/// Remote transport — always disabled by default.
///
/// Safe default: no network access unless explicitly overridden.
pub struct RemoteTransport {
    name: String,
    #[allow(dead_code)]
    local_node: NodeId,
    enabled: bool,
}

impl RemoteTransport {
    pub fn new(local_node: NodeId) -> Self {
        let name = format!("remote:{}", local_node.as_str());
        RemoteTransport {
            name,
            local_node,
            enabled: false,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

impl Transport for RemoteTransport {
    fn name(&self) -> &str {
        &self.name
    }

    fn send_handshake(&mut self, _to: &NodeId, _handshake: &SyncHandshake) -> Result<(), String> {
        if !self.enabled {
            Err("remote transport disabled".into())
        } else {
            Err("remote transport not yet implemented".into())
        }
    }

    fn send_response(&mut self, _to: &NodeId, _response: &SyncResponse) -> Result<(), String> {
        if !self.enabled {
            Err("remote transport disabled".into())
        } else {
            Err("remote transport not yet implemented".into())
        }
    }

    fn send_segment(&mut self, _to: &NodeId, _segment: &EventLogSegment) -> Result<(), String> {
        if !self.enabled {
            Err("remote transport disabled".into())
        } else {
            Err("remote transport not yet implemented".into())
        }
    }

    fn receive(&mut self) -> Result<Option<TransportResult>, String> {
        if !self.enabled {
            Err("remote transport disabled".into())
        } else {
            Ok(None)
        }
    }

    fn can_reach(&self, _node_id: &NodeId) -> bool {
        self.enabled
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remote_transport_disabled_by_default() {
        let t = RemoteTransport::new(NodeId::new("test"));
        assert!(!t.is_enabled());
        assert!(!t.can_reach(&NodeId::new("any")));
    }

    #[test]
    fn test_remote_transport_operations_fail_when_disabled() {
        let mut t = RemoteTransport::new(NodeId::new("test"));
        let handshake = SyncHandshake {
            node_id: NodeId::new("other"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };
        let result = t.send_handshake(&NodeId::new("other"), &handshake);
        assert_eq!(result, Err("remote transport disabled".to_string()));
    }

    #[test]
    fn test_remote_transport_enable() {
        let mut t = RemoteTransport::new(NodeId::new("test"));
        t.set_enabled(true);
        assert!(t.is_enabled());
    }

    #[test]
    fn test_remote_transport_enabled_but_unimplemented() {
        let mut t = RemoteTransport::new(NodeId::new("test"));
        t.set_enabled(true);
        let handshake = SyncHandshake {
            node_id: NodeId::new("other"),
            last_known_sequence: 0,
            event_log_hash: 0,
        };
        let result = t.send_handshake(&NodeId::new("other"), &handshake);
        assert_eq!(result, Err("remote transport not yet implemented".to_string()));
    }

    #[test]
    fn test_remote_transport_receive_disabled() {
        let mut t = RemoteTransport::new(NodeId::new("test"));
        assert!(t.receive().is_err());
    }
}
