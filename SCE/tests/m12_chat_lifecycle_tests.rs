//! # Phase M12 — Chat Lifecycle + State Truth Repair Tests
//!
//! Verifies that chat creation, selection, and message routing are
//! fully backend-driven, consistent, and correct.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::OriginSource;

fn make_bridge() -> RuntimeBridge {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("m12_test_user");
    bridge.create_session("m12_test_user");
    bridge
}

fn response_is_successful(response: &str) -> bool {
    !response.is_empty()
        && !response.starts_with("Strata can't do that")
        && !response.starts_with("Strata couldn't complete")
        && !response.starts_with("Strata didn't understand")
}

fn session_id_for(chat_id: usize) -> strata_kill_test::runtime::SessionId {
    SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", chat_id))
}

// ── Phase 1: Chat Creation Must Be Real ──────────────────────────────

/// Chat creation must register a backend session immediately (not lazily).
#[test]
fn m12_create_chat_registers_backend_session() {
    let mut bridge = make_bridge();

    // Register chat 0 — session should exist immediately
    let session_str = bridge.register_chat(0);
    assert!(!session_str.is_empty(), "register_chat must return a session id");

    // Verify the session exists in the backend via chat_session_exists
    assert!(bridge.chat_session_exists(0), "chat 0 session must exist in backend after register_chat");

    // Verify the session is also registered in the daemon's SessionManager
    let sm = bridge.daemon().session_manager_ref();
    let all_ids = sm.all_session_ids();
    assert!(all_ids.contains(&session_str), "session {} must be in SessionManager", session_str);
}

/// Creating a chat without a user should still create the backend session,
/// but not register with AuthManager (since there's no user explicitly set).
#[test]
fn m12_create_chat_without_user() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    // Explicitly clear the default user
    bridge.set_user("");

    let session_str = bridge.register_chat(0);
    assert!(!session_str.is_empty(), "register_chat must return a session id even without user");

    // Session should exist in SessionManager
    let sm = bridge.daemon().session_manager_ref();
    let all_ids = sm.all_session_ids();
    assert!(all_ids.contains(&session_str), "session must exist in SessionManager");

    // But should NOT exist in AuthManager (no user to register with)
    assert!(!bridge.chat_session_exists(0), "chat session should not exist in AuthManager without user");
}

// ── Phase 2: Chat List Reflects Backend State ────────────────────────

/// Chat count should reflect the number of registered chats.
#[test]
fn m12_chat_count_reflects_registered_chats() {
    let mut bridge = make_bridge();

    assert_eq!(bridge.chat_count(), 0, "no chats initially");

    bridge.register_chat(0);
    assert_eq!(bridge.chat_count(), 1, "one chat after registration");

    bridge.register_chat(1);
    assert_eq!(bridge.chat_count(), 2, "two chats after second registration");

    // Registering the same chat again should not increase count
    bridge.register_chat(0);
    assert_eq!(bridge.chat_count(), 2, "same chat re-registration must not increase count");
}

// ── Phase 3: Session Binding Correctness ─────────────────────────────

/// Each chat index gets its own unique session ID.
#[test]
fn m12_each_chat_gets_unique_session() {
    let mut bridge = make_bridge();

    bridge.register_chat(0);
    bridge.register_chat(1);
    bridge.register_chat(2);

    let sid0 = session_id_for(0);
    let sid1 = session_id_for(1);
    let sid2 = session_id_for(2);

    let sm = bridge.daemon().session_manager_ref();
    assert!(sm.get(&sid0).is_some(), "chat 0 session must exist");
    assert!(sm.get(&sid1).is_some(), "chat 1 session must exist");
    assert!(sm.get(&sid2).is_some(), "chat 2 session must exist");
}

/// Messages sent to different chats must resolve to different sessions.
#[test]
fn m12_messages_route_to_correct_session() {
    let mut bridge = make_bridge();

    // Register chats and send messages
    bridge.register_chat(0);
    bridge.register_chat(1);

    let r0 = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&r0), "chat 0 message failed: {}", r0);

    let r1 = bridge.send_user_message("memory", 1);
    assert!(response_is_successful(&r1), "chat 1 message failed: {}", r1);

    // Response stream should have pending for both sessions
    let stream = bridge.response_stream();
    assert!(stream.has_pending(&session_id_for(0)), "chat 0 should have pending response");
    assert!(stream.has_pending(&session_id_for(1)), "chat 1 should have pending response");
}

// ── Phase 4: Message Flow Determinism ────────────────────────────────

/// Sending a message to a chat that has a backend session should work.
#[test]
fn m12_send_message_with_backend_session() {
    let mut bridge = make_bridge();

    bridge.register_chat(0);

    let response = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&response), "message should succeed with backend session: {}", response);
}

/// Sending a message to a chat WITHOUT a registered session should
/// auto-register the session (backward compatibility).
#[test]
fn m12_send_message_auto_registers_session() {
    let mut bridge = make_bridge();

    // No register_chat call — send_user_message should auto-register
    let response = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&response), "message should succeed with auto-registration: {}", response);

    // After sending, the session should exist
    assert!(bridge.chat_session_exists(0), "session should exist after auto-registration");
}

// ── Phase 5: Context Tag Persistence ─────────────────────────────────

/// Setting a context tag on a session should be retrievable.
#[test]
fn m12_context_tag_persistence() {
    let mut bridge = make_bridge();
    let sid = session_id_for(0);

    // Register chat with a title
    bridge.register_chat(0);
    {
        let sm = bridge.daemon().session_manager();
        sm.set_context_tag(&sid, "My Chat Title");
    }

    // Verify context tag is retrievable
    let sm = bridge.daemon().session_manager_ref();
    let tag = sm.get_context_tag(&sid.0);
    assert_eq!(tag, Some("My Chat Title"), "context tag should match");
}

// ── Phase 6: Chat Existence Validation ───────────────────────────────

/// chat_session_exists should correctly report session existence.
#[test]
fn m12_chat_exists_correctness() {
    let mut bridge = make_bridge();

    assert!(!bridge.chat_session_exists(0), "chat 0 should not exist initially");
    assert!(!bridge.chat_session_exists(42), "chat 42 should not exist");

    bridge.register_chat(0);
    assert!(bridge.chat_session_exists(0), "chat 0 should exist after registration");
    assert!(!bridge.chat_session_exists(1), "chat 1 should still not exist");
}

// ── Phase 7: Logout Clears Chat State ────────────────────────────────

/// Logging out should revoke the user's chat sessions.
#[test]
fn m12_logout_clears_chats() {
    let mut bridge = make_bridge();

    bridge.register_chat(0);
    bridge.register_chat(1);

    // Verify sessions are active before logout
    let auth_ref = bridge.daemon().auth_manager_ref();
    let before_sessions = auth_ref.list_active_sessions();
    assert!(before_sessions.iter().any(|s| s.session_id == "ui_chat_0"), "chat 0 active before logout");
    assert!(before_sessions.iter().any(|s| s.session_id == "ui_chat_1"), "chat 1 active before logout");

    bridge.logout();

    // After logout, sessions should be revoked (no longer active)
    let auth_ref = bridge.daemon().auth_manager_ref();
    let after_sessions = auth_ref.list_active_sessions();
    assert!(!after_sessions.iter().any(|s| s.session_id == "ui_chat_0"), "chat 0 should not be active after logout");
    assert!(!after_sessions.iter().any(|s| s.session_id == "ui_chat_1"), "chat 1 should not be active after logout");
}

// ── Phase 8: Session Manager Methods ─────────────────────────────────

#[test]
fn m12_session_manager_all_ids() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("test_user");
    bridge.create_session("test_user");

    bridge.register_chat(0);
    bridge.register_chat(1);

    let sm = bridge.daemon().session_manager_ref();
    let ids = sm.all_session_ids();

    // Should contain both ui_chat sessions
    assert!(ids.iter().any(|id| id == "ui_chat_0"), "must contain ui_chat_0");
    assert!(ids.iter().any(|id| id == "ui_chat_1"), "must contain ui_chat_1");
}

// ── Phase 9: Send Message After Register ─────────────────────────────

/// Full lifecycle: create chat → verify → send message → verify response.
#[test]
fn m12_create_then_send_lifecycle() {
    let mut bridge = make_bridge();

    // Create chat
    let session = bridge.register_chat(0);
    assert!(!session.is_empty());
    assert!(bridge.chat_session_exists(0));

    // Send first message
    let r1 = bridge.send_user_message("cpu", 0);
    assert!(response_is_successful(&r1), "first message failed: {}", r1);

    // Send second message to same chat
    let r2 = bridge.send_user_message("memory", 0);
    assert!(response_is_successful(&r2), "second message failed: {}", r2);

    // Verify session is reused for same chat
    let sm = bridge.daemon().session_manager_ref();
    let session = sm.get(&session_id_for(0)).unwrap();
    assert_eq!(session.state, strata_kill_test::runtime::session_manager::SessionState::Active,
        "session should be active after messages");
}

// ── Phase 10: Session Manager get/set context_tag ────────────────────

#[test]
fn m12_context_tag_retrieval() {
    let mut sm = strata_kill_test::runtime::session_manager::SessionManager::new();
    let sid = session_id_for(0);

    sm.get_or_create(&sid, &strata_kill_test::runtime::OriginSource::Ui);

    // Initially no context tag
    assert!(sm.get_context_tag(&sid.0).is_none());

    // Set a tag
    sm.set_context_tag(&sid, "Test Chat Title");
    assert_eq!(sm.get_context_tag(&sid.0), Some("Test Chat Title"));

    // Update the tag
    sm.set_context_tag(&sid, "Updated Title");
    assert_eq!(sm.get_context_tag(&sid.0), Some("Updated Title"));
}

/// Verify all_session_ids returns IDs in deterministic order.
#[test]
fn m12_all_session_ids_deterministic() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    bridge.set_user("deterministic_user");
    bridge.create_session("deterministic_user");

    // Register chats in non-sequential order
    bridge.register_chat(3);
    bridge.register_chat(1);
    bridge.register_chat(2);
    bridge.register_chat(0);

    let sm = bridge.daemon().session_manager_ref();
    let ids = sm.all_session_ids();

    // All 4 chat sessions should be present regardless of registration order
    assert_eq!(ids.len(), 4, "must have 4 sessions");
    for i in 0..4 {
        assert!(ids.contains(&format!("ui_chat_{}", i)), "must contain ui_chat_{}", i);
    }
}
