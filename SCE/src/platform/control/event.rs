//! Control event model.
//!
//! All control actions emit ControlEvents. These events integrate
//! into the existing execution graph system — each event is a node
//! in the deterministic event stream.

use crate::platform::control::error::ExecutionError;
use crate::platform::control::execution_state::ExecutionStateSummary;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::mode::ExecutionMode;
use crate::platform::control::permission::PermissionState;
use crate::platform::control::ControlSource;
use crate::platform::control::DenialReason;
use std::collections::BTreeMap;

/// A recorded control action.
///
/// All fields are deterministic — no system time, no random values.
/// Timestamps are logical sequence numbers, not wall clock time.
///
/// Every execution, including failures and denials, produces exactly
/// one ControlEvent. Event identifiers are deterministic for a given
/// execution trace.
#[derive(Debug, Clone)]
pub struct ControlEvent {
    /// Unique event ID, e.g. "ctrl_000042".
    pub id: String,
    /// Logical sequence number (monotonic, deterministic).
    pub timestamp_sequence: u64,
    /// Origin of the intent.
    pub source: ControlSource,
    /// The structured user/system intent.
    pub intent: ControlIntent,
    /// Execution mode at time of execution.
    pub execution_mode: ExecutionMode,
    /// Human-readable description of the resolved action.
    pub resolved_action: String,
    /// Authorization state at time of execution.
    pub permission_state: PermissionState,
    /// Phase-level trace for audit and replay.
    pub phase_trace: PhaseTrace,
    /// Record of tool invocations.
    pub tool_calls: Vec<ExecutedToolCall>,
    /// Whether the operation succeeded or was denied.
    pub outcome: ControlOutcome,
    /// Phase E: execution state summary for graph-level events.
    pub execution_state_summary: Option<ExecutionStateSummary>,
    /// The user who initiated this event.
    pub user_id: String,
    /// The session under which this event was executed.
    pub session_id: String,
}

/// Phase-level trace recorded for every ControlEvent.
///
/// Captures the outcome of each pipeline phase for audit,
/// replay verification, and debugging.
#[derive(Debug, Clone)]
pub struct PhaseTrace {
    /// Capability ID matched in Phase 1 (if any).
    pub capability_id: Option<String>,
    /// Permission resolution outcome.
    pub permission_outcome: String,
    /// Tool name dispatched in Phase 3 (if any).
    pub tool_name: Option<String>,
    /// Parent event ID for composite sub-events.
    pub parent_event_id: Option<String>,
}

impl PhaseTrace {
    /// Create an empty phase trace (default for Legacy mode or stubs).
    pub fn empty() -> Self {
        PhaseTrace {
            capability_id: None,
            permission_outcome: String::new(),
            tool_name: None,
            parent_event_id: None,
        }
    }
}

/// Outcome of a control action.
#[derive(Debug, Clone)]
pub enum ControlOutcome {
    Completed {
        output: String,
    },
    Denied {
        reason: DenialReason,
    },
    Failed {
        error: ExecutionError,
    },
    /// D6 distributed event outcome.
    Distributed(DistributedOutcome),
}

impl ControlOutcome {
    /// Canonical classification key for replay comparison.
    ///
    /// Returns a stable string discriminating the outcome variant,
    /// ignoring the payload. Used to compare event structure without
    /// comparing tool output or error messages.
    pub fn classification_key(&self) -> &'static str {
        match self {
            ControlOutcome::Completed { .. } => "completed",
            ControlOutcome::Denied { .. } => "denied",
            ControlOutcome::Failed { .. } => "failed",
            ControlOutcome::Distributed(_) => "distributed",
        }
    }
}

/// D6 Distributed Network Event.
///
/// All distributed network operations produce deterministic events
/// that flow through the same event stream as control actions.
#[derive(Debug, Clone)]
pub enum DistributedOutcome {
    NodeConnected {
        node_id: String,
        node_type: String,
    },
    NodeDisconnected {
        node_id: String,
    },
    SyncStarted {
        peer_id: String,
        local_sequence: u64,
        remote_sequence: u64,
    },
    SyncCompleted {
        peer_id: String,
        segments_exchanged: u64,
        events_synced: u64,
    },
    SyncFailed {
        peer_id: String,
        reason: String,
    },
    ConflictDetected {
        conflict_type: String,
        node_id: String,
    },
    ConflictResolved {
        conflict_type: String,
        resolution: String,
    },
    SegmentReceived {
        from: String,
        start_seq: u64,
        end_seq: u64,
        hash: u64,
    },
    SegmentRejected {
        from: String,
        reason: String,
    },
    NodeRegistration {
        node_id: String,
        node_type: String,
    },
    LogReconstructed {
        sequence_count: u64,
        hash: u64,
    },
}

/// Record of a single tool invocation during a control action.
#[derive(Debug, Clone)]
pub struct ExecutedToolCall {
    pub tool_name: String,
    pub args: String,
    pub result: String,
    pub success: bool,
    pub sequence: u64,
}

/// Deterministic stream of ControlEvents.
///
/// All events are stored in insertion order. No deletions, no mutations.
/// The stream is replayable — given the same intents in the same order,
/// the exact same events are produced.
#[derive(Debug, Clone)]
pub struct ControlEventStream {
    events: BTreeMap<String, ControlEvent>,
    insertion_order: Vec<String>,
    sequence_counter: u64,
}

impl ControlEventStream {
    pub fn new() -> Self {
        ControlEventStream {
            events: BTreeMap::new(),
            insertion_order: Vec::new(),
            sequence_counter: 0,
        }
    }

    /// Atomically commit a fully constructed event to the stream.
    ///
    /// The event MUST be fully built before calling this method.
    /// Both `events` and `insertion_order` are updated together.
    /// The sequence counter is incremented as part of the commit.
    fn commit_event(&mut self, event: ControlEvent) {
        let id = event.id.clone();
        self.insertion_order.push(id.clone());
        self.events.insert(id, event);
    }

    /// Record a successful control action.
    pub fn record(
        &mut self,
        event_id: String,
        source: ControlSource,
        intent: ControlIntent,
        permission_state: PermissionState,
        tool_calls: Vec<String>,
        output: String,
        user_id: String,
        session_id: String,
    ) {
        self.record_with_trace(
            event_id,
            source,
            intent,
            permission_state,
            tool_calls,
            output,
            PhaseTrace::empty(),
            user_id,
            session_id,
        );
    }

    /// Record a completed control action with phase trace metadata.
    ///
    /// Unlike record(), this also captures the capability_id and tool_name
    /// from the phase trace, enabling event trace completeness (G6).
    pub fn record_with_trace(
        &mut self,
        event_id: String,
        source: ControlSource,
        intent: ControlIntent,
        permission_state: PermissionState,
        tool_calls: Vec<String>,
        output: String,
        phase_trace: PhaseTrace,
        user_id: String,
        session_id: String,
    ) {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let event = ControlEvent {
            id: event_id.clone(),
            timestamp_sequence: seq,
            source,
            intent,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: String::new(),
            permission_state,
            phase_trace,
            tool_calls: tool_calls
                .into_iter()
                .enumerate()
                .map(|(i, result)| ExecutedToolCall {
                    tool_name: format!("tool_{}", i),
                    args: String::new(),
                    result,
                    success: true,
                    sequence: seq + i as u64,
                })
                .collect(),
            outcome: ControlOutcome::Completed { output },
            execution_state_summary: None,
            user_id,
            session_id,
        };

        self.commit_event(event);
    }

    /// Record a denied control action.
    pub fn record_denial(
        &mut self,
        event_id: String,
        source: ControlSource,
        intent: ControlIntent,
        reason: DenialReason,
        user_id: String,
        session_id: String,
    ) {
        self.record_denial_with_trace(event_id, source, intent, reason, PhaseTrace::empty(), user_id, session_id)
    }

    /// Record a denied control action with phase trace metadata.
    pub fn record_denial_with_trace(
        &mut self,
        event_id: String,
        source: ControlSource,
        intent: ControlIntent,
        reason: DenialReason,
        phase_trace: PhaseTrace,
        user_id: String,
        session_id: String,
    ) {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let event = ControlEvent {
            id: event_id.clone(),
            timestamp_sequence: seq,
            source,
            intent,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: String::new(),
            permission_state: crate::platform::control::permission::PermissionState::Pending {
                request_id: String::new(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace,
            tool_calls: vec![],
            outcome: ControlOutcome::Denied { reason },
            execution_state_summary: None,
            user_id,
            session_id,
        };

        self.commit_event(event);
    }

    /// Record a failed control action with a structured error.
    ///
    /// Every failure, including invariant violations and bypass detections,
    /// produces exactly one ControlEvent.
    pub fn record_failure(
        &mut self,
        event_id: String,
        source: ControlSource,
        intent: ControlIntent,
        error: ExecutionError,
        user_id: String,
        session_id: String,
    ) {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let event = ControlEvent {
            id: event_id.clone(),
            timestamp_sequence: seq,
            source,
            intent,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: format!("error: {}", error.to_message()),
            permission_state: crate::platform::control::permission::PermissionState::Pending {
                request_id: String::new(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace: PhaseTrace::empty(),
            tool_calls: vec![],
            outcome: ControlOutcome::Failed { error },
            execution_state_summary: None,
            user_id,
            session_id,
        };

        self.commit_event(event);
    }

    /// Record a D6 distributed network event.
    pub fn record_distributed(
        &mut self,
        event_id: String,
        source: ControlSource,
        outcome: DistributedOutcome,
        user_id: String,
        session_id: String,
    ) {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let intent = crate::platform::control::intent::ControlIntent::Distributed(
            format!("{:?}", outcome),
        );

        let event = ControlEvent {
            id: event_id.clone(),
            timestamp_sequence: seq,
            source,
            intent,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: format!("distributed: {:?}", outcome),
            permission_state: crate::platform::control::permission::PermissionState::Granted {
                permission_id: String::new(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace: PhaseTrace::empty(),
            tool_calls: vec![],
            outcome: ControlOutcome::Distributed(outcome),
            execution_state_summary: None,
            user_id,
            session_id,
        };

        self.commit_event(event);
    }

    /// Record a graph-level execution outcome with summary.
    ///
    /// This is emitted once per TaskGraph execution after all nodes
    /// have completed. The summary provides aggregate counts without
    /// embedding the full ExecutionState.
    pub fn record_graph_outcome(
        &mut self,
        event_id: String,
        source: ControlSource,
        summary: ExecutionStateSummary,
        result: String,
        user_id: String,
        session_id: String,
    ) {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let event = ControlEvent {
            id: event_id.clone(),
            timestamp_sequence: seq,
            source,
            intent: crate::platform::control::intent::ControlIntent::GetCPUUsage,
            execution_mode: ExecutionMode::Legacy,
            resolved_action: result,
            permission_state: crate::platform::control::permission::PermissionState::Granted {
                permission_id: String::new(),
                tier: crate::platform::control::permission::PermissionTier::ReadOnly,
            },
            phase_trace: PhaseTrace::empty(),
            tool_calls: vec![],
            outcome: ControlOutcome::Completed { output: String::new() },
            execution_state_summary: Some(summary),
            user_id,
            session_id,
        };

        self.commit_event(event);
    }

    /// Get a specific event by ID.
    pub fn get_event(&self, event_id: &str) -> Option<&ControlEvent> {
        self.events.get(event_id)
    }

    /// List all event IDs in insertion order.
    pub fn list_events(&self) -> &[String] {
        &self.insertion_order
    }

    /// Number of recorded events.
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Iterate over all events in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &ControlEvent> {
        self.insertion_order
            .iter()
            .filter_map(move |id| self.events.get(id))
    }
}

impl Default for ControlEventStream {
    fn default() -> Self {
        Self::new()
    }
}
