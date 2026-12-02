//! # Phase M2 — Session Isolation Tests
//!
//! Tests that multiple chat sessions remain fully isolated with no
//! cross-contamination of state, session IDs, or responses.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::OriginSource;

/// Two chats produce different SessionIds.
#[test]
fn m2_isolation_different_session_ids() {
    let sid0 = {
        let mut sb = strata_kill_test::gui::bridge::SessionBridge::new();
        sb.resolve(0)
    };
    let sid1 = {
        let mut sb = strata_kill_test::gui::bridge::SessionBridge::new();
        sb.resolve(1)
    };

    assert_ne!(sid0, sid1, "chat 0 and chat 1 must have different SessionIds");
}

/// Two chats have independent session registrations in the daemon.
#[test]
fn m2_isolation_both_sessions_registered() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("cpu", 0);
    bridge.send_user_message("memory", 1);

    let id0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let id1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");

    let sm = bridge.daemon().session_manager();
    assert!(sm.get(&id0).is_some(), "session for chat 0 should exist");
    assert!(sm.get(&id1).is_some(), "session for chat 1 should exist");
}

/// Message in chat 0 does not affect chat 1's session state.
#[test]
fn m2_isolation_no_cross_contamination() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("cpu", 0);

    let id1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");
    let sm = bridge.daemon().session_manager();

    // Chat 1 should NOT be active yet (not touched)
    // Actually it might be None since we never resolved it
    assert!(sm.get(&id1).is_none() || sm.get(&id1).unwrap().state != strata_kill_test::runtime::session_manager::SessionState::Active);
}

/// Each chat's session isolation is preserved through the response stream.
#[test]
fn m2_isolation_response_stream_independent() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("help", 0);
    bridge.send_user_message("cpu", 1);

    let sid0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let sid1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");

    let stream = bridge.response_stream();

    // Both sessions have pending responses
    assert!(stream.has_pending(&sid0));
    assert!(stream.has_pending(&sid1));

    // Polling session 0 doesn't affect session 1
    let _ = stream.poll(&sid0);
    assert!(stream.has_pending(&sid1), "polling session 0 should not affect session 1");
}

/// Multiple messages to the same chat all go to the same session.
#[test]
fn m2_isolation_same_chat_same_session() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("help", 0);
    bridge.send_user_message("cpu", 0);
    bridge.send_user_message("memory", 0);

    let id0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let sm = bridge.daemon().session_manager();

    let session = sm.get(&id0);
    assert!(session.is_some(), "session for chat 0 should exist after multiple messages");
    assert_eq!(session.unwrap().origin_source, OriginSource::Ui);
}

/// Creating a new chat after existing ones gets a unique session.
#[test]
fn m2_isolation_chats_created_sequentially() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    for chat_id in 0..10 {
        bridge.send_user_message("help", chat_id);
    }

    let sm = bridge.daemon().session_manager();
    for chat_id in 0..10 {
        let id = SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", chat_id));
        assert!(
            sm.get(&id).is_some(),
            "session for chat {} should exist",
            chat_id
        );
    }
}

/// Each chat's output is independent even with the same command.
#[test]
fn m2_isolation_identical_commands_independent_output() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let r0 = bridge.send_user_message("help", 0);
    let r1 = bridge.send_user_message("help", 1);

    // Outputs are identical (deterministic), but each chat received its own copy
    assert_eq!(r0, r1);

    // Verify both sessions have their own response
    let sid0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let sid1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");

    let stream = bridge.response_stream();
    assert!(stream.has_pending(&sid0));
    assert!(stream.has_pending(&sid1));
}
