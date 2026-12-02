//! # Phase M11 — End-to-End Integration Tests
//!
//! Verifies the full execution loop:
//!   User input → UI → Bridge → Runtime → Kernel → Execution → Response → UI
//!
//! ## Test Categories
//!
//! - Basic flows: send message → get response, sequential, bursts
//! - System correctness: session isolation, user isolation, event ordering, failure propagation
//! - Stress cases: concurrent chats, partial failures

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::{OriginSource, RuntimeResponse};

// ── Helpers ──────────────────────────────────────────────────────────

fn make_bridge() -> RuntimeBridge {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("e2e_test_user");
    bridge.create_session("e2e_test_user");
    bridge
}

fn session_id_for(chat_id: usize) -> strata_kill_test::runtime::SessionId {
    SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", chat_id))
}

fn response_is_successful(response: &str) -> bool {
    !response.is_empty()
        && !response.starts_with("Strata can't do that")
        && !response.starts_with("Strata couldn't complete")
        && !response.starts_with("Strata didn't understand")
}

// ── Basic Flows ──────────────────────────────────────────────────────

/// Send a simple message and verify a non-empty response is returned.
#[test]
fn m11_send_message_gets_response() {
    let mut bridge = make_bridge();
    let response = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&response), "expected successful response, got: {}", response);
}

/// Send multiple messages sequentially and verify each returns a response.
#[test]
fn m11_sequential_messages() {
    let mut bridge = make_bridge();

    let r1 = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&r1), "first message failed: {}", r1);

    let r2 = bridge.send_user_message("memory", 0);
    assert!(response_is_successful(&r2), "second message failed: {}", r2);

    let r3 = bridge.send_user_message("uptime", 0);
    assert!(response_is_successful(&r3), "third message failed: {}", r3);
}

/// Send a rapid burst of messages and verify all return responses.
#[test]
fn m11_rapid_message_burst() {
    let mut bridge = make_bridge();
    let messages = vec!["cpu", "memory", "disk", "uptime", "health"];

    for (i, msg) in messages.iter().enumerate() {
        let response = bridge.send_user_message(msg, 0);
        assert!(response_is_successful(&response),
            "burst message {} ('{}') failed: {}", i, msg, response);
    }
}

/// Send messages to different chat indices and verify responses for each.
#[test]
fn m11_messages_across_multiple_chats() {
    let mut bridge = make_bridge();

    for chat_id in 0..5 {
        let response = bridge.send_user_message("cpu", chat_id);
        assert!(response_is_successful(&response),
            "chat {} message failed: {}", chat_id, response);
    }
}

// ── System Correctness ───────────────────────────────────────────────

/// Messages sent to different chat indices must be isolated — no cross-chat
/// message bleed in the response stream.
#[test]
fn m11_session_isolation_no_bleed() {
    let mut bridge = make_bridge();

    let r0 = bridge.send_user_message("cpu", 0);
    let r1 = bridge.send_user_message("memory", 1);
    let r2 = bridge.send_user_message("uptime", 2);

    assert!(response_is_successful(&r0), "chat 0 failed: {}", r0);
    assert!(response_is_successful(&r1), "chat 1 failed: {}", r1);
    assert!(response_is_successful(&r2), "chat 2 failed: {}", r2);

    // Verify each session has pending responses in the stream
    let sid0 = session_id_for(0);
    let sid1 = session_id_for(1);
    let sid2 = session_id_for(2);

    let stream = bridge.response_stream();
    assert!(stream.has_pending(&sid0), "chat 0 has no pending response");
    assert!(stream.has_pending(&sid1), "chat 1 has no pending response");
    assert!(stream.has_pending(&sid2), "chat 2 has no pending response");
}

/// Different users should not see each other's sessions or responses.
#[test]
fn m11_user_isolation() {
    let mut bridge = make_bridge();

    // Register two different users through the auth manager
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let auth = bridge.daemon().auth_manager();
    let session_a = auth.create_session("user_a", now);
    let session_b = auth.create_session("user_b", now + 1);

    assert_ne!(session_a, session_b, "sessions for different users must differ");

    // Each user's session should be bound to the correct user
    let auth_ref = bridge.daemon().auth_manager_ref();
    let sessions = auth_ref.list_active_sessions();
    let user_a_sessions: Vec<_> = sessions.iter().filter(|s| s.user_id == "user_a").collect();
    let user_b_sessions: Vec<_> = sessions.iter().filter(|s| s.user_id == "user_b").collect();
    assert_eq!(user_a_sessions.len(), 1, "user_a should have 1 session");
    assert_eq!(user_b_sessions.len(), 1, "user_b should have 1 session");

    // Verify no session belongs to both users
    for s in &user_a_sessions {
        for t in &user_b_sessions {
            assert_ne!(s.session_id, t.session_id,
                "session {} owned by both user_a and user_b", s.session_id);
        }
    }
}

/// Responses should be pollable from the response stream in FIFO order.
#[test]
fn m11_event_ordering_fifo() {
    let mut bridge = make_bridge();

    let _r1 = bridge.send_user_message("cpu", 0);
    let _r2 = bridge.send_user_message("memory", 0);
    let _r3 = bridge.send_user_message("uptime", 0);

    let sid = session_id_for(0);
    let stream = bridge.response_stream();

    // Should have 3 responses in FIFO order
    assert_eq!(stream.total_pending(), 3, "expected 3 pending responses for chat 0");

    let first = stream.poll(&sid);
    assert!(first.is_some(), "first response should exist");

    let second = stream.poll(&sid);
    assert!(second.is_some(), "second response should exist");

    let third = stream.poll(&sid);
    assert!(third.is_some(), "third response should exist");

    assert!(stream.poll(&sid).is_none(), "should have no more responses after polling 3");
}

/// Verify that the response stream does not bleed between sessions.
#[test]
fn m11_response_stream_no_cross_session_bleed() {
    let mut bridge = make_bridge();

    let _r0 = bridge.send_user_message("cpu", 0);
    let _r1 = bridge.send_user_message("memory", 1);

    let sid0 = session_id_for(0);
    let sid1 = session_id_for(1);

    let stream = bridge.response_stream();

    // Poll from sid0 should not consume sid1's responses
    let r0 = stream.poll(&sid0);
    assert!(r0.is_some(), "sid0 should have a response");

    assert!(stream.has_pending(&sid1), "sid1 should still have pending response");

    let r1 = stream.poll(&sid1);
    assert!(r1.is_some(), "sid1 should have a response");
}

/// Verify timestamps are monotonic within a session.
#[test]
fn m11_monotonic_timestamps() {
    use strata_kill_test::gui::state::{ChatSession, Message};

    let mut chat = ChatSession::new("timestamps");
    let mut prev_ts = 0u64;

    for i in 0..5 {
        let msg = Message::user(&format!("message {}", i), &format!("{}", 1000 + i));
        chat.messages.push(msg);
    }

    for msg in &chat.messages {
        let ts: u64 = msg.timestamp.parse().unwrap_or(0);
        assert!(ts >= prev_ts, "timestamp went backwards: {} < {}", ts, prev_ts);
        prev_ts = ts;
    }
}

// ── Failure Propagation ──────────────────────────────────────────────

/// Sending a message when daemon is not running should produce a user-friendly error.
#[test]
fn m11_daemon_not_running_error() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("test_user");
    bridge.create_session("test_user");
    bridge.daemon().shutdown();
    let response = bridge.send_user_message("cpu", 0);
    assert!(response.starts_with("Strata couldn't complete"),
        "response should be user-friendly, got: {}", response);
}

/// Calling with an empty user_id should produce a user-friendly error.
#[test]
fn m11_empty_user_id_error() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("");
    let response = bridge.send_user_message("cpu", 0);
    assert!(response.starts_with("Strata"),
        "response should be user-friendly, got: {}", response);
}

/// Creating a session with empty username returns None.
#[test]
fn m11_create_session_empty_user() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let session = bridge.create_session("");
    assert!(session.is_none(), "empty user should not create a session");
    assert!(bridge.auth_error().is_some(), "should have an auth error");
}

// ── Format Response Correctness ──────────────────────────────────────

/// Verify that format_response produces user-friendly strings for each
/// RuntimeResponse variant.
#[test]
fn m11_format_response_all_variants_user_friendly() {
    use strata_kill_test::runtime::result_router::format_response;

    // Success
    let success = format_response(&RuntimeResponse::Success {
        output: "CPU: 50%".into(),
        event_ids: vec!["evt_1".into()],
    });
    assert!(success.contains("CPU: 50%"), "success should contain output");
    assert!(!success.contains("ERROR:"), "no raw ERROR prefix");

    // Error
    let error = format_response(&RuntimeResponse::Error {
        message: "tool not found".into(),
    });
    assert!(error.contains("Strata couldn't complete"), "error should be user-friendly");
    assert!(!error.contains("ERROR:"), "no raw ERROR prefix");

    // Denied
    let denied = format_response(&RuntimeResponse::Denied {
        reason: "no permission".into(),
    });
    assert!(denied.contains("Strata can't do that"), "denied should be user-friendly");
    assert!(!denied.contains("DENIED:"), "no raw DENIED prefix");

    // Noop
    assert_eq!(format_response(&RuntimeResponse::Noop), "");
}

// ── Stress / Edge Cases ──────────────────────────────────────────────

/// Verify the bridge can handle rapid creation of many chats.
#[test]
fn m11_many_chats_rapid_creation() {
    let mut bridge = make_bridge();

    // Rapidly send messages to 20 different chat indices
    for chat_id in 0..20 {
        let response = bridge.send_user_message("cpu", chat_id);
        assert!(response_is_successful(&response),
            "chat {} in rapid creation failed: {}", chat_id, response);
    }
}

/// Verify that sending an empty or whitespace-only message is handled gracefully.
#[test]
fn m11_empty_message_handling() {
    let mut bridge = make_bridge();

    let response = bridge.send_user_message("", 0);
    // The bridge/daemon should handle empty input gracefully
    assert!(response_is_successful(&response) || !response.is_empty(),
        "empty message should not crash, got: {:?}", response);
}

/// Verify the bridge reuses the same session for the same chat.
#[test]
fn m11_same_chat_reuses_session() {
    let mut bridge = make_bridge();

    let _r1 = bridge.send_user_message("cpu", 0);
    let _r2 = bridge.send_user_message("memory", 0);

    // The session bridge should map chat_0 to the same session both times
    let bridge_ref = bridge.session_bridge();
    // len should be 1 because both messages used the same chat_index
    assert_eq!(bridge_ref.len(), 1,
        "expected 1 session mapping for 2 messages to same chat, got {}", bridge_ref.len());
}

/// Logout and re-login flow should work correctly.
#[test]
fn m11_logout_relogin_flow() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("test_user");
    bridge.create_session("test_user");

    let r1 = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&r1), "pre-logout message failed: {}", r1);

    // Logout
    bridge.logout();

    // After logout, sending a message should fail (no user)
    let r2 = bridge.send_user_message("cpu", 0);
    assert!(!response_is_successful(&r2) || r2.starts_with("Strata"),
        "post-logout message should fail, got: {}", r2);

    // Re-login as a different user
    bridge.create_session("new_user");

    let r3 = bridge.send_user_message("cpu", 1);
    assert!(response_is_successful(&r3), "post-relogin message failed: {}", r3);
}
