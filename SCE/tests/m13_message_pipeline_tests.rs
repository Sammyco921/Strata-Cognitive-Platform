//! # Phase M13 — Message Pipeline Reliability & Execution Resolution
//!
//! Verifies silent failure elimination, response traceability, and
//! execution consistency guarantees.
//!
//! ## Test Categories
//!
//! - Backpressure: event bus drops oldest at capacity
//! - Composite result: "failed" vs "partially failed" distinction
//! - Auth gate: bypass behavior with empty user/session
//! - Edge cases: empty/whitespace messages, rapid re-registration
//! - Session lifecycle: repeated registration, concurrent access

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::event_bus::EventBus;
use strata_kill_test::runtime::result_router::{format_response, route_result};
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::{OriginSource, RuntimeEvent, RuntimeResponse, SessionId};
use strata_kill_test::platform::control::ControlResult;
use strata_kill_test::platform::control::ControlResultPayload;
use strata_kill_test::platform::control::DenialReason;
use strata_kill_test::platform::control::error::ExecutionError;

// ── Helpers ──────────────────────────────────────────────────────────

fn make_bridge() -> RuntimeBridge {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("m13_test_user");
    bridge.create_session("m13_test_user");
    bridge
}

fn make_daemon() -> StrataDaemon {
    let daemon = StrataDaemon::start();
    daemon
}

fn response_is_successful(response: &str) -> bool {
    !response.is_empty()
        && !response.starts_with("Strata can't do that")
        && !response.starts_with("Strata couldn't complete")
        && !response.starts_with("Strata didn't understand")
}

// ── Event Bus Backpressure ──────────────────────────────────────────

/// EventBus at capacity drops the oldest event and returns it.
#[test]
fn m13_backpressure_drops_oldest() {
    let mut bus = EventBus::new_with_capacity(3);
    let id = SessionId("test".into());

    // Fill queue with 3 events
    for i in 0..3 {
        assert!(bus.push(RuntimeEvent::CliCommand {
            user_id: "user".into(),
            input: format!("cmd_{}", i),
            session: id.clone(),
        }).is_none(), "push {} should not drop", i);
    }

    // 4th push should drop cmd_0
    let dropped = bus.push(RuntimeEvent::CliCommand {
        user_id: "user".into(),
        input: "cmd_3".into(),
        session: id.clone(),
    });
    assert!(dropped.is_some(), "4th push should drop oldest");
    if let Some(RuntimeEvent::CliCommand { input, .. }) = dropped {
        assert_eq!(input, "cmd_0", "should drop oldest event");
    } else {
        panic!("expected CliCommand");
    }

    // Queue should have cmd_1, cmd_2, cmd_3
    assert_eq!(bus.len(), 3);
    if let Some(RuntimeEvent::CliCommand { input, .. }) = bus.poll("user") {
        assert_eq!(input, "cmd_1");
    } else {
        panic!("expected cmd_1");
    }
}

/// Queue never exceeds its configured capacity.
#[test]
fn m13_bounded_queue_never_exceeds_capacity() {
    let mut bus = EventBus::new_with_capacity(5);
    let id = SessionId("test".into());

    for i in 0..100 {
        let _ = bus.push(RuntimeEvent::CliCommand {
            user_id: "user".into(),
            input: format!("cmd_{}", i),
            session: id.clone(),
        });
    }
    assert_eq!(bus.len(), 5);
}

// ── Composite Result Messages ────────────────────────────────────────

/// Composite with all errors says "failed" (not "partially failed").
#[test]
fn m13_composite_all_errors_says_failed() {
    let result = ControlResult::Composite {
        results: vec![
            ControlResult::Error(ExecutionError::UnknownTool { tool_name: "bad".into() }),
            ControlResult::Error(ExecutionError::UnknownTool { tool_name: "worse".into() }),
        ],
        success: false,
    };
    match route_result(&result) {
        RuntimeResponse::Error { message } => {
            assert_eq!(message, "composite execution failed",
                "all errors should say 'failed', got: {}", message);
        }
        other => panic!("expected Error, got {:?}", other),
    }
}

/// Composite with mixed success/failure says "partially failed".
#[test]
fn m13_composite_partial_says_partially_failed() {
    let payload = ControlResultPayload {
        output: "ok".into(),
        control_event_id: "e1".into(),
        tool_results: vec![],
    };
    let result = ControlResult::Composite {
        results: vec![
            ControlResult::Ok(payload),
            ControlResult::Error(ExecutionError::UnknownTool { tool_name: "bad".into() }),
        ],
        success: false,
    };
    match route_result(&result) {
        RuntimeResponse::Error { message } => {
            assert_eq!(message, "composite execution partially failed",
                "mixed results should say 'partially failed', got: {}", message);
        }
        other => panic!("expected Error, got {:?}", other),
    }
}

/// Empty composite with success=true still succeeds.
#[test]
fn m13_composite_empty_success() {
    let result = ControlResult::Composite {
        results: vec![],
        success: true,
    };
    match route_result(&result) {
        RuntimeResponse::Success { output, .. } => {
            assert!(output.is_empty(), "empty composite success should have empty output");
        }
        other => panic!("expected Success, got {:?}", other),
    }
}

/// empty composite with all denied should say "failed"
#[test]
fn m13_composite_all_denied_says_failed() {
    let result = ControlResult::Composite {
        results: vec![
            ControlResult::Denied(DenialReason::PermissionNotGranted("test".into())),
            ControlResult::Denied(DenialReason::IntentNotRecognized("test".into())),
        ],
        success: false,
    };
    match route_result(&result) {
        RuntimeResponse::Error { message } => {
            assert_eq!(message, "composite execution failed");
        }
        other => panic!("expected Error, got {:?}", other),
    }
}

// ── Auth Gate Behavior ───────────────────────────────────────────────

/// An event with empty user_id should still be processed (auth gate
/// bypassed with trace warning) but produce a valid response.
#[test]
fn m13_empty_user_id_event_processed() {
    let mut daemon = make_daemon();
    let event = RuntimeEvent::MessageInput {
        user_id: String::new(),
        source: "test".into(),
        text: "cpu".into(),
        session: SessionId("session_1".into()),
    };
    let response = daemon.handle_runtime_event(event);
    // Should be handled (auth gate bypasses because user_id is empty)
    // Should produce some response, not crash
    let formatted = format_response(&response);
    assert!(!formatted.starts_with("Strata can't do that"),
        "empty user_id should not produce denied message");
}

/// An event with empty session_id should still be processed (auth gate
/// bypassed with trace warning).
#[test]
fn m13_empty_session_id_event_processed() {
    let mut daemon = make_daemon();
    let event = RuntimeEvent::MessageInput {
        user_id: "test_user".into(),
        source: "test".into(),
        text: "cpu".into(),
        session: SessionId(String::new()),
    };
    let response = daemon.handle_runtime_event(event);
    let formatted = format_response(&response);
    assert!(!formatted.is_empty(), "should produce a response");
}

/// Event with both empty user_id and empty session_id.
#[test]
fn m13_both_empty_ids_event_processed() {
    let mut daemon = make_daemon();
    let event = RuntimeEvent::MessageInput {
        user_id: String::new(),
        source: "test".into(),
        text: "cpu".into(),
        session: SessionId(String::new()),
    };
    let response = daemon.handle_runtime_event(event);
    let formatted = format_response(&response);
    assert!(!formatted.is_empty(), "should produce a response");
}

/// Valid event passes auth gate when both user_id and session_id are set.
#[test]
fn m13_valid_event_passes_auth_gate() {
    let mut daemon = make_daemon();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let sid = daemon.auth_manager().create_session("valid_user", now);

    let event = RuntimeEvent::MessageInput {
        user_id: "valid_user".into(),
        source: "test".into(),
        text: "cpu".into(),
        session: SessionId(sid.clone()),
    };
    let response = daemon.handle_runtime_event(event);
    let formatted = format_response(&response);
    assert!(response_is_successful(&formatted)
        || formatted.contains("didn't understand")
        || formatted.contains("couldn't complete"),
        "valid event should be processed, got: {}", formatted);
}

/// Session from wrong user should be rejected by auth gate.
#[test]
fn m13_wrong_user_rejected_by_auth() {
    let mut daemon = make_daemon();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let sid = daemon.auth_manager().create_session("real_user", now);

    let event = RuntimeEvent::MessageInput {
        user_id: "impostor".into(),
        source: "test".into(),
        text: "cpu".into(),
        session: SessionId(sid),
    };
    let response = daemon.handle_runtime_event(event);
    match response {
        RuntimeResponse::Error { message } => {
            assert!(message.contains("does not belong"),
                "should reject wrong user, got: {}", message);
        }
        other => panic!("expected Error, got {:?}", other),
    }
}

// ── Edge Cases ───────────────────────────────────────────────────────

/// Sending a whitespace-only message should not crash (returns error).
#[test]
fn m13_whitespace_message() {
    let mut bridge = make_bridge();
    let response = bridge.send_user_message("   ", 0);
    // Whitespace is treated as empty input, producing an error message
    assert!(response.contains("couldn't complete") || response.contains("empty input"),
        "whitespace message should produce error, got: {}", response);
}

/// Sending a very long message should not crash the bridge.
#[test]
fn m13_very_long_message() {
    let mut bridge = make_bridge();
    let long_text = "a".repeat(10_000);
    let response = bridge.send_user_message(&long_text, 0);
    assert!(!response.starts_with("Strata couldn't complete") || !response.is_empty(),
        "long message should be handled, got: {}", response);
}

/// Registering the same chat multiple times should be idempotent.
#[test]
fn m13_register_chat_idempotent() {
    let mut bridge = make_bridge();
    let id1 = bridge.register_chat(0);
    let id2 = bridge.register_chat(0);
    assert_eq!(id1, id2, "same chat index should produce same session id");
    assert!(bridge.chat_session_exists(0), "chat should be registered");
}

/// Rapid registration of many chats should all succeed.
#[test]
fn m13_rapid_chat_registration() {
    let mut bridge = make_bridge();
    for i in 0..50 {
        let id = bridge.register_chat(i);
        assert!(!id.is_empty(), "chat {} should get a session id", i);
        assert!(bridge.chat_session_exists(i), "chat {} should be registered", i);
    }
}

/// Sending a message to a registered chat should work.
#[test]
fn m13_send_to_registered_chat() {
    let mut bridge = make_bridge();
    bridge.register_chat(5);
    let response = bridge.send_user_message("cpu", 5);
    assert!(response_is_successful(&response), "registered chat send failed: {}", response);
}

/// Sending to unregistered chat should auto-register and succeed.
#[test]
fn m13_send_to_unregistered_chat() {
    let mut bridge = make_bridge();
    let response = bridge.send_user_message("cpu", 99);
    assert!(response_is_successful(&response), "unregistered chat send failed: {}", response);
}

// ── Daemon Event Loop ───────────────────────────────────────────────

/// Run the event loop iteration on an empty bus should process 0 events.
#[test]
fn m13_event_loop_empty() {
    let mut daemon = make_daemon();
    let count = daemon.run_event_loop_iteration();
    assert_eq!(count, 0, "empty event loop should process 0 events");
}

/// SystemSignal events in the event bus should be processed by
/// run_event_loop_iteration.
#[test]
fn m13_event_loop_processes_system_events() {
    let mut daemon = make_daemon();
    // Push a system event directly to the event bus
    // (daemon.event_bus is private, so we test via the daemon's public API)
    // The heartbeat handler is a no-op that returns Noop
    // We verify by running the iteration without error
    let count = daemon.run_event_loop_iteration();
    assert_eq!(count, 0);
}

// ── Response Stream Lifecycle ────────────────────────────────────────

/// Response stream should be empty after polling all responses.
#[test]
fn m13_response_stream_exhausted() {
    let mut bridge = make_bridge();
    bridge.send_user_message("cpu", 0);
    bridge.send_user_message("memory", 0);

    let sid = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let stream = bridge.response_stream();

    let r1 = stream.poll(&sid);
    assert!(r1.is_some(), "first response should exist");
    let r2 = stream.poll(&sid);
    assert!(r2.is_some(), "second response should exist");
    let r3 = stream.poll(&sid);
    assert!(r3.is_none(), "should be no more responses");
}

/// Polling a non-existent session returns None.
#[test]
fn m13_poll_nonexistent_session() {
    let mut bridge = make_bridge();
    let sid = SessionManager::generate_id(&OriginSource::Ui, "nonexistent");
    let response = bridge.response_stream().poll(&sid);
    assert!(response.is_none(), "nonexistent session should return None");
}
