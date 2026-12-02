use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::platform::runtime::kernel_bridge::{GoalState, MemorySnapshot};

pub type SessionId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    Paused,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMetadata {
    pub created_at: u64,
    pub updated_at: u64,
    pub kernel_call_count: u64,
    pub tags: Vec<String>,
}

impl SessionMetadata {
    pub fn new() -> Self {
        SessionMetadata {
            created_at: 0,
            updated_at: 0,
            kernel_call_count: 0,
            tags: Vec::new(),
        }
    }

    pub fn increment_call_count(&mut self) {
        self.kernel_call_count += 1;
    }
}

impl Default for SessionMetadata {
    fn default() -> Self {
        Self::new()
    }
}

/// A single command entry in the session history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionEntry {
    pub input: String,
    pub trace_id: String,
    pub command_index: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalSnapshot {
    pub label: String,
    pub state: GoalState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySnapshotEntry {
    pub label: String,
    pub snapshot: MemorySnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: SessionId,
    pub status: SessionStatus,
    pub metadata: SessionMetadata,
    pub trace_ids: Vec<String>,
    pub history: Vec<SessionEntry>,
    pub goal_snapshots: Vec<GoalSnapshot>,
    pub memory_snapshots: Vec<MemorySnapshotEntry>,
    pub properties: BTreeMap<String, String>,
}

impl Session {
    pub fn new(id: SessionId) -> Self {
        Session {
            id,
            status: SessionStatus::Active,
            metadata: SessionMetadata::new(),
            trace_ids: Vec::new(),
            history: Vec::new(),
            goal_snapshots: Vec::new(),
            memory_snapshots: Vec::new(),
            properties: BTreeMap::new(),
        }
    }

    pub fn add_trace(&mut self, trace_id: String) {
        self.trace_ids.push(trace_id);
        self.metadata.increment_call_count();
    }

    pub fn record_entry(&mut self, input: String, trace_id: String) {
        let entry = SessionEntry {
            command_index: self.metadata.kernel_call_count,
            input,
            trace_id,
        };
        self.history.push(entry);
    }

    pub fn record_goal_snapshot(&mut self, label: String, state: GoalState) {
        self.goal_snapshots.push(GoalSnapshot { label, state });
    }

    pub fn record_memory_snapshot(&mut self, label: String, snapshot: MemorySnapshot) {
        self.memory_snapshots.push(MemorySnapshotEntry { label, snapshot });
    }

    pub fn set_property(&mut self, key: String, value: String) {
        self.properties.insert(key, value);
    }

    pub fn get_property(&self, key: &str) -> Option<&String> {
        self.properties.get(key)
    }

    pub fn close(&mut self) {
        self.status = SessionStatus::Closed;
    }
}
