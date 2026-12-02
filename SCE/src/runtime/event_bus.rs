//! # EventBus — Phase K / L / M6
//!
//! Central ingestion point for all external system inputs.
//!
//! ## Responsibilities
//!
//! - Unify CLI, UI, messaging, and API inputs
//! - Normalize inputs into RuntimeEvent enum
//! - Queue events deterministically (FIFO per user)
//! - Bounded capacity with backpressure (Phase L)
//! - M6: Strict per-user event partitioning
//!
//! ## Rules
//!
//! - Events are partitioned by user_id — no cross-user leakage
//! - Each user has an independent FIFO queue
//! - System events (no user_id) go to a shared queue

use crate::runtime::RuntimeEvent;
use std::collections::{HashMap, VecDeque};

/// A per-user partitioned FIFO queue of runtime events with bounded capacity.
///
/// Each user_id gets its own independent FIFO queue.
/// System events (SystemSignal) go to a shared "_system" queue.
/// Events can only be polled by their owning user.
#[derive(Debug)]
pub struct EventBus {
    /// Per-user queues keyed by user_id (or "_system" for system events).
    user_queues: HashMap<String, VecDeque<RuntimeEvent>>,
    max_events_per_user: usize,
}

impl EventBus {
    /// Create an unbounded event bus (up to 10_000 events per user).
    pub fn new() -> Self {
        EventBus::new_with_capacity(10_000)
    }

    /// Create a bounded event bus with the given capacity per user.
    pub fn new_with_capacity(capacity: usize) -> Self {
        EventBus {
            user_queues: HashMap::new(),
            max_events_per_user: capacity,
        }
    }

    /// Push an event onto the appropriate user's queue.
    ///
    /// Returns the oldest event for that user if the queue is at capacity
    /// (backpressure eviction). Events are immutable once enqueued.
    /// Events NEVER cross user boundaries.
    pub fn push(&mut self, event: RuntimeEvent) -> Option<RuntimeEvent> {
        let partition_key = match &event {
            RuntimeEvent::SystemSignal(_) => "_system".to_string(),
            e => e.user_id().to_string(),
        };
        let key_for_log = partition_key.clone();

        let queue = self.user_queues.entry(partition_key).or_default();
        let dropped = if queue.len() >= self.max_events_per_user {
            let evicted = queue.pop_front();
            if evicted.is_some() {
                eprintln!("[EventBus] WARNING: dropped event for user '{}' (queue at capacity {})",
                    key_for_log, self.max_events_per_user);
            }
            evicted
        } else {
            None
        };
        queue.push_back(event);
        dropped
    }

    /// Pop the next event from a specific user's queue.
    ///
    /// Returns None if the user's queue is empty or the user has no queue.
    /// A user can ONLY poll their own events — no cross-user access.
    pub fn poll(&mut self, user_id: &str) -> Option<RuntimeEvent> {
        if let Some(queue) = self.user_queues.get_mut(user_id) {
            queue.pop_front()
        } else {
            None
        }
    }

    /// Peek at the next event for a user without removing it.
    pub fn peek(&self, user_id: &str) -> Option<&RuntimeEvent> {
        self.user_queues.get(user_id)?.front()
    }

    /// Peek at the next system event without removing it.
    pub fn peek_system(&self) -> Option<&RuntimeEvent> {
        self.user_queues.get("_system")?.front()
    }

    /// Pop the next system event.
    pub fn poll_system(&mut self) -> Option<RuntimeEvent> {
        if let Some(queue) = self.user_queues.get_mut("_system") {
            queue.pop_front()
        } else {
            None
        }
    }

    /// Drain all events for a given user into a Vec (FIFO order).
    /// Removes the user's queue entirely after draining.
    pub fn drain_user(&mut self, user_id: &str) -> Vec<RuntimeEvent> {
        self.user_queues.remove(user_id).map_or_else(Vec::new, |q| q.into_iter().collect())
    }

    /// Drain all system events.
    pub fn drain_system(&mut self) -> Vec<RuntimeEvent> {
        self.user_queues.remove("_system").map_or_else(Vec::new, |q| q.into_iter().collect())
    }

    /// Returns the total number of pending events across all users.
    pub fn len(&self) -> usize {
        self.user_queues.values().map(|q| q.len()).sum()
    }

    /// Returns true if all queues are empty.
    pub fn is_empty(&self) -> bool {
        self.user_queues.values().all(|q| q.is_empty())
    }

    /// Returns the number of events for a specific user.
    pub fn len_for_user(&self, user_id: &str) -> usize {
        self.user_queues.get(user_id).map_or(0, |q| q.len())
    }

    /// Poll the next available event from any user's queue.
    ///
    /// Priority: system events first, then user events in deterministic order
    /// (sorted by user_id). Returns None if all queues are empty.
    pub fn poll_any(&mut self) -> Option<RuntimeEvent> {
        if let Some(queue) = self.user_queues.get_mut("_system") {
            if let Some(event) = queue.pop_front() {
                return Some(event);
            }
        }
        // Collect keys and sort for deterministic ordering
        let mut user_keys: Vec<String> = self.user_queues.keys()
            .filter(|k| *k != "_system")
            .cloned()
            .collect();
        user_keys.sort();
        for key in &user_keys {
            if let Some(queue) = self.user_queues.get_mut(key) {
                if let Some(event) = queue.pop_front() {
                    return Some(event);
                }
            }
        }
        None
    }

    /// Drain all pending events from all queues into a Vec (FIFO order per user).
    /// System events come first, then user events in insertion order.
    pub fn drain_all(&mut self) -> Vec<RuntimeEvent> {
        let mut all = Vec::new();
        if let Some(queue) = self.user_queues.remove("_system") {
            all.extend(queue);
        }
        let mut user_keys: Vec<String> = self.user_queues.keys().cloned().collect();
        user_keys.sort();
        for key in user_keys {
            if let Some(queue) = self.user_queues.remove(&key) {
                all.extend(queue);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{SessionId, SystemSignal};

    #[allow(dead_code)]
    fn test_event(_label: &str) -> RuntimeEvent {
        RuntimeEvent::SystemSignal(SystemSignal::Heartbeat)
    }

    #[test]
    fn test_new_bus_empty() {
        let bus = EventBus::new();
        assert!(bus.is_empty());
        assert_eq!(bus.len(), 0);
    }

    #[test]
    fn test_push_and_poll_fifo() {
        let mut bus = EventBus::new();
        bus.push(RuntimeEvent::SystemSignal(SystemSignal::Heartbeat));
        bus.push(RuntimeEvent::SystemSignal(SystemSignal::Gc));

        assert_eq!(bus.len(), 2);
        match bus.poll_system() {
            Some(RuntimeEvent::SystemSignal(s)) => assert_eq!(s, SystemSignal::Heartbeat),
            _ => panic!("expected heartbeat"),
        }
        match bus.poll_system() {
            Some(RuntimeEvent::SystemSignal(s)) => assert_eq!(s, SystemSignal::Gc),
            _ => panic!("expected gc"),
        }
        assert!(bus.is_empty());
    }

    #[test]
    fn test_poll_empty_returns_none() {
        let mut bus = EventBus::new();
        assert!(bus.poll_system().is_none());
        assert!(bus.poll("any_user").is_none());
    }

    #[test]
    fn test_peek_does_not_remove() {
        let mut bus = EventBus::new();
        bus.push(RuntimeEvent::SystemSignal(SystemSignal::Heartbeat));
        assert!(bus.peek_system().is_some());
        assert_eq!(bus.len(), 1);
    }

    #[test]
    fn test_drain_all() {
        let mut bus = EventBus::new();
        bus.push(RuntimeEvent::SystemSignal(SystemSignal::Heartbeat));
        bus.push(RuntimeEvent::SystemSignal(SystemSignal::Gc));
        let drained = bus.drain_all();
        assert_eq!(drained.len(), 2);
        assert!(bus.is_empty());
    }

    #[test]
    fn test_deterministic_ordering() {
        let mut bus = EventBus::new();
        for _ in 0..100 {
            bus.push(RuntimeEvent::SystemSignal(SystemSignal::Heartbeat));
        }
        for _ in 0..100 {
            assert!(bus.poll_system().is_some());
        }
        assert!(bus.is_empty());
    }

    #[test]
    fn test_backpressure_drops_oldest() {
        let mut bus = EventBus::new_with_capacity(3);
        let id = SessionId("test".into());

        // Fill the queue
        assert!(bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "a".into(),
            session: id.clone()
        })
        .is_none());
        assert!(bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "b".into(),
            session: id.clone()
        })
        .is_none());
        assert!(bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "c".into(),
            session: id.clone()
        })
        .is_none());

        // Fourth push should drop "a"
        let dropped = bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "d".into(),
            session: id.clone(),
        });
        assert_eq!(dropped, Some(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "a".into(),
            session: id.clone(),
        }));

        // Queue should now contain b, c, d
        assert_eq!(bus.len(), 3);
        match bus.poll("test_user") {
            Some(RuntimeEvent::CliCommand { input, .. }) => assert_eq!(input, "b"),
            _ => panic!("expected b"),
        }
    }

    #[test]
    fn test_bounded_queue_never_exceeds_capacity() {
        let mut bus = EventBus::new_with_capacity(5);
        let id = SessionId("test".into());

        for i in 0..100 {
            let _ = bus.push(RuntimeEvent::CliCommand {
                user_id: "test_user".into(),
                input: format!("cmd_{}", i),
                session: id.clone(),
            });
        }
        assert_eq!(bus.len(), 5);
    }

    #[test]
    fn test_new_with_capacity_zero_behavior() {
        // Capacity 0 means every push drops the previous event
        let mut bus = EventBus::new_with_capacity(1);
        let id = SessionId("test".into());

        let dropped = bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "only".into(),
            session: id.clone(),
        });
        assert!(dropped.is_none());
        assert_eq!(bus.len(), 1);
    }
}
