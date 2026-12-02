//! D6 — Distributed Companion Network + Offline-First Reconciliation Layer.
//!
//! Distributed consistency across multiple independent Strata nodes.
//! This is NOT a cloud system. NOT shared global state.
//! Each node is fully functional offline, fully deterministic,
//! and self-reconstructable from its event log.
//!
//! NON-NEGOTIABLE INVARIANTS:
//! 1. Event log is the single source of truth
//! 2. No heuristic reconciliation allowed
//! 3. Event segments are immutable
//! 4. Nodes are independent and self-sufficient
//! 5. System must be fully offline-capable

pub mod conflict;
pub mod log;
pub mod node;
pub mod sync;
pub mod transport;

use crate::platform::control::event::ControlEventStream;
use crate::platform::distributed::node::{NodeId, NodeInfo, NodeState};
use crate::platform::distributed::sync::SyncEngine;
use std::collections::BTreeMap;

/// Registry of known nodes in the distributed network.
#[derive(Debug, Clone)]
pub struct NodeRegistry {
    nodes: BTreeMap<NodeId, NodeInfo>,
    local_node_id: NodeId,
}

impl NodeRegistry {
    pub fn new(local_node_id: NodeId) -> Self {
        NodeRegistry {
            nodes: BTreeMap::new(),
            local_node_id,
        }
    }

    pub fn register(&mut self, info: NodeInfo) {
        self.nodes.insert(info.node_id.clone(), info);
    }

    pub fn unregister(&mut self, node_id: &NodeId) {
        self.nodes.remove(node_id);
    }

    pub fn get(&self, node_id: &NodeId) -> Option<&NodeInfo> {
        self.nodes.get(node_id)
    }

    pub fn list_nodes(&self) -> Vec<&NodeInfo> {
        self.nodes.values().collect()
    }

    pub fn local_node_id(&self) -> &NodeId {
        &self.local_node_id
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

/// The Distributed Runtime — orchestrates sync, reconciliation, and transport.
///
/// Owns the sync engine, node registry, and distributed event log.
pub struct DistributedRuntime {
    registry: NodeRegistry,
    sync_engine: SyncEngine,
    event_stream: ControlEventStream,
    state: NodeState,
    #[allow(dead_code)]
    sequence_counter: u64,
}

impl DistributedRuntime {
    pub fn new(local_node_id: NodeId) -> Self {
        let registry = NodeRegistry::new(local_node_id.clone());
        let state = NodeState::new(local_node_id.clone());
        DistributedRuntime {
            registry,
            sync_engine: SyncEngine::new(),
            event_stream: ControlEventStream::new(),
            state,
            sequence_counter: 0,
        }
    }

    pub fn registry(&self) -> &NodeRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut NodeRegistry {
        &mut self.registry
    }

    pub fn sync_engine(&self) -> &SyncEngine {
        &self.sync_engine
    }

    pub fn event_stream(&self) -> &ControlEventStream {
        &self.event_stream
    }

    pub fn state(&self) -> &NodeState {
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_registry_create() {
        let id = NodeId::new("test-node");
        let registry = NodeRegistry::new(id.clone());
        assert_eq!(registry.local_node_id(), &id);
        assert_eq!(registry.node_count(), 0);
    }

    #[test]
    fn test_node_registry_register_and_list() {
        let mut registry = NodeRegistry::new(NodeId::new("local"));
        let remote = NodeInfo {
            node_id: NodeId::new("remote-1"),
            node_type: node::NodeType::Companion,
            last_known_sequence: 0,
            capabilities: node::NodeCapabilities::default(),
        };
        registry.register(remote.clone());
        assert_eq!(registry.node_count(), 1);
        assert!(registry.get(&remote.node_id).is_some());
    }

    #[test]
    fn test_node_registry_unregister() {
        let mut registry = NodeRegistry::new(NodeId::new("local"));
        let remote = NodeInfo {
            node_id: NodeId::new("remote-1"),
            node_type: node::NodeType::Companion,
            last_known_sequence: 0,
            capabilities: node::NodeCapabilities::default(),
        };
        registry.register(remote.clone());
        assert_eq!(registry.node_count(), 1);
        registry.unregister(&remote.node_id);
        assert_eq!(registry.node_count(), 0);
    }

    #[test]
    fn test_distributed_runtime_create() {
        let rt = DistributedRuntime::new(NodeId::new("test"));
        assert_eq!(rt.registry().local_node_id().as_str(), "test");
        assert_eq!(rt.event_stream().event_count(), 0);
    }

    #[test]
    fn test_registry_deterministic_ordering() {
        let mut registry = NodeRegistry::new(NodeId::new("local"));
        let ids = vec!["z-node", "a-node", "m-node"];
        for id in &ids {
            registry.register(NodeInfo {
                node_id: NodeId::new(id),
                node_type: node::NodeType::DesktopReplica,
                last_known_sequence: 0,
                capabilities: node::NodeCapabilities::default(),
            });
        }
        let nodes = registry.list_nodes();
        // BTreeMap guarantees deterministic ordering
        assert_eq!(nodes[0].node_id.as_str(), "a-node");
        assert_eq!(nodes[1].node_id.as_str(), "m-node");
        assert_eq!(nodes[2].node_id.as_str(), "z-node");
    }
}
