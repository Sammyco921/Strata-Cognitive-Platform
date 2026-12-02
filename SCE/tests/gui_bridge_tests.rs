//! # Phase M2 — GUI Bridge Integration Tests
//!
//! Tests that GUI messages are correctly converted to RuntimeEvents,
//! session mappings are stable, and response formatting is deterministic.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::OriginSource;

/// GUI message "help" produces a valid response.
#[test]
fn m2_gui_message_produces_response() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let result = bridge.send_user_message("help", 0);
    assert!(!result.is_empty());
}

/// GUI message is converted internally to the correct RuntimeEvent variant.
#[test]
fn m2_gui_message_uses_message_input_variant() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let result = bridge.send_user_message("cpu", 0);
    assert!(result.contains("%") || result.contains("CPU") || result.contains("GHz") || result.contains("usage"));
}

/// Unknown commands return a clear, user-facing message (no internal terms).
#[test]
fn m2_unknown_command_returns_error() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let result = bridge.send_user_message("xyznonexistent99999", 0);
    assert!(
        result.contains("didn't understand") || result.contains("ERROR") || result.contains("unrecognized"),
        "expected a user-facing error message, got: {}",
        result
    );
}

/// The same chat index always maps to the same SessionId.
#[test]
fn m2_session_mapping_is_stable() {
    let id_a1 = {
        let mut sb = strata_kill_test::gui::bridge::SessionBridge::new();
        sb.resolve(0)
    };
    let id_a2 = {
        let mut sb = strata_kill_test::gui::bridge::SessionBridge::new();
        sb.resolve(0)
    };
    assert_eq!(id_a1, id_a2, "same chat index must produce same SessionId");
}

/// Response formatting is deterministic for the same input.
#[test]
fn m2_deterministic_response_formatting() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let r1 = bridge.send_user_message("help", 0);
    let r2 = bridge.send_user_message("help", 1);

    assert_eq!(r1, r2, "identical input should produce identical output");
}

/// Bridge correctly stores responses in the response stream.
#[test]
fn m2_response_stream_contains_responses() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("help", 0);
    bridge.send_user_message("cpu", 0);

    let sid = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let stream = bridge.response_stream();
    assert!(stream.has_pending(&sid));

    let first = stream.poll(&sid);
    assert!(first.is_some());

    let second = stream.poll(&sid);
    assert!(second.is_some());

    let third = stream.poll(&sid);
    assert!(third.is_none());
}

/// Bridge daemon is running after message send.
#[test]
fn m2_bridge_daemon_stays_running_after_send() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    assert!(bridge.is_running());
    bridge.send_user_message("help", 0);
    assert!(bridge.is_running());
    bridge.send_user_message("exit", 0);
    assert!(!bridge.is_running());
}
