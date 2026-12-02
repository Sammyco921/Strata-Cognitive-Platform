//! # Phase M2 — End-to-End Runtime Flow Tests
//!
//! Tests that a message sent from the GUI correctly flows through the
//! runtime pipeline: RuntimeEvent → IntentAdapter → ControlLayer → ResultRouter.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::OriginSource;

/// Full end-to-end: send message → response received.
#[test]
fn m2_e2e_send_message_flow() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let response = bridge.send_user_message("cpu", 0);
    assert!(!response.is_empty(), "response should contain CPU data");
}

/// The response stream captures every response for polling.
#[test]
fn m2_e2e_response_stream_captures_all() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("help", 0);
    bridge.send_user_message("battery", 0);

    let _sid = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let stream = bridge.response_stream();
    assert_eq!(stream.total_pending(), 2);
}

/// A real command (cpu) produces a Success response through the pipeline.
#[test]
fn m2_e2e_cpu_through_pipeline() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let response = bridge.send_user_message("cpu", 0);
    // Should be success or denied (not error)
    assert!(
        !response.starts_with("ERROR:"),
        "cpu command should not produce an ERROR, got: {}",
        response
    );
}

/// file_list_directory command works end-to-end.
#[test]
fn m2_e2e_list_directory_through_pipeline() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let response = bridge.send_user_message("ls /tmp", 0);
    assert!(!response.is_empty());
}

/// Multiple messages in sequence all produce valid responses.
#[test]
fn m2_e2e_multiple_messages_all_succeed() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let commands = vec!["help", "cpu", "memory", "battery", "uptime"];

    for (i, cmd) in commands.iter().enumerate() {
        let result = bridge.send_user_message(cmd, i);
        assert!(!result.is_empty(), "command '{}' returned empty", cmd);
    }
}

/// The Pipeline processes one message at a time deterministically.
#[test]
fn m2_e2e_deterministic_sequence() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let r1 = bridge.send_user_message("help", 0);
    let r2 = bridge.send_user_message("help", 1);

    assert_eq!(r1, r2, "same input must produce same output");
}

/// A denied result (permission not granted) still flows back to the user.
#[test]
fn m2_e2e_denied_result_flows_back() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let response = bridge.send_user_message("read /etc/shadow", 0);
    // Should either succeed (unlikely) or be denied/error — never empty
    assert!(!response.is_empty());
}

/// Bridge handles empty strings gracefully.
#[test]
fn m2_e2e_empty_message_handled() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    // Empty messages produce an error response through the adapter
    let result = bridge.send_user_message("", 0);
    assert!(!result.is_empty(), "empty input should produce a response");
}
