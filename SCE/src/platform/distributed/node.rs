//! Node identity, state, and capability model for D6 distributed network.

use std::collections::BTreeMap;

/// Unique node identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(String);

impl NodeId {
    pub fn new(id: &str) -> Self {
        NodeId(id.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Type of node in the distributed network.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeType {
    Primary,
    Companion,
    MobileReplica,
    DesktopReplica,
    OfflineAgent,
}

/// Node capabilities — what a node can do.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeCapabilities {
    pub can_sync: bool,
    pub can_host_agents: bool,
    pub can_route_tasks: bool,
    pub max_event_retention: u64,
}

impl Default for NodeCapabilities {
    fn default() -> Self {
        NodeCapabilities {
            can_sync: true,
            can_host_agents: false,
            can_route_tasks: false,
            max_event_retention: 10000,
        }
    }
}

/// Information about a known node.
#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub node_id: NodeId,
    pub node_type: NodeType,
    pub last_known_sequence: u64,
    pub capabilities: NodeCapabilities,
}

/// Node state derived from event log.
///
/// CRITICAL RULE: Always derived from event log, never stored independently.
#[derive(Debug, Clone)]
pub struct NodeState {
    pub node_id: NodeId,
    pub last_event_sequence: u64,
    pub event_log_hash: u64,
    pub permission_snapshot: BTreeMap<String, bool>,
}

impl NodeState {
    pub fn new(node_id: NodeId) -> Self {
        NodeState {
            node_id,
            last_event_sequence: 0,
            event_log_hash: 0,
            permission_snapshot: BTreeMap::new(),
        }
    }

    /// Update state from a new sequence and hash.
    /// Deterministic: same inputs produce same state.
    pub fn update(&mut self, sequence: u64, hash: u64) {
        self.last_event_sequence = sequence;
        self.event_log_hash = hash;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_id_create() {
        let id = NodeId::new("node-1");
        assert_eq!(id.as_str(), "node-1");
    }

    #[test]
    fn test_node_id_equality() {
        let a = NodeId::new("same");
        let b = NodeId::new("same");
        assert_eq!(a, b);
    }

    #[test]
    fn test_node_id_ordering() {
        let a = NodeId::new("a");
        let b = NodeId::new("b");
        assert!(a < b);
    }

    #[test]
    fn test_node_state_create() {
        let state = NodeState::new(NodeId::new("test"));
        assert_eq!(state.last_event_sequence, 0);
        assert_eq!(state.event_log_hash, 0);
        assert!(state.permission_snapshot.is_empty());
    }

    #[test]
    fn test_node_state_update() {
        let mut state = NodeState::new(NodeId::new("test"));
        state.update(42, 0xdeadbeef);
        assert_eq!(state.last_event_sequence, 42);
        assert_eq!(state.event_log_hash, 0xdeadbeef);
    }

    #[test]
    fn test_node_capabilities_default() {
        let caps = NodeCapabilities::default();
        assert!(caps.can_sync);
        assert!(!caps.can_host_agents);
    }

    #[test]
    fn test_node_type_variants() {
        let types = vec![
            NodeType::Primary,
            NodeType::Companion,
            NodeType::MobileReplica,
            NodeType::DesktopReplica,
            NodeType::OfflineAgent,
        ];
        assert_eq!(types.len(), 5);
    }

    #[test]
    fn test_node_info_create() {
        let info = NodeInfo {
            node_id: NodeId::new("remote"),
            node_type: NodeType::Companion,
            last_known_sequence: 100,
            capabilities: NodeCapabilities::default(),
        };
        assert_eq!(info.node_id.as_str(), "remote");
        assert_eq!(info.last_known_sequence, 100);
    }
}
