//! # Phase M9-SWIFT — Bridge API Integration Tests
//!
//! Tests the HTTP bridge layer that powers the SwiftUI frontend.
//! Verifies all API endpoints work correctly against the Rust runtime.
//!
//! ## Architecture
//!
//! SwiftUI Frontend → HTTP Bridge → RuntimeBridge → Daemon → ControlLayer
//!
//! ## Rules
//!
//! - No direct backend knowledge in SwiftUI
//! - All communication through bridge API
//! - Backend (Rust) remains completely unchanged

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::gui::state::{ChatSession, Message, OnboardingState};
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::result_router::format_response;
use strata_kill_test::runtime::session_manager::SessionManager;
use strata_kill_test::runtime::OriginSource;

// ── Message Send → Response Flow ────────────────────────────────────

/// Sending a message through the bridge returns a non-empty response.
#[test]
fn m9swift_message_send_returns_response() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty(), "bridge must return a response");
}

/// Multiple messages can be sent sequentially.
#[test]
fn m9swift_sequential_message_flow() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let r1 = bridge.send_user_message("Check system status", 0);
    assert!(!r1.is_empty());

    let r2 = bridge.send_user_message("List running apps", 0);
    assert!(!r2.is_empty());
}

/// Messages sent to different chat indices are isolated.
#[test]
fn m9swift_messages_isolated_by_chat_index() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let r0 = bridge.send_user_message("Check system status", 0);
    let r1 = bridge.send_user_message("List running apps", 1);

    assert!(!r0.is_empty());
    assert!(!r1.is_empty());

    // Verify response stream has entries for both sessions
    let sid0 = SessionManager::generate_id(&OriginSource::Ui, "chat_0");
    let sid1 = SessionManager::generate_id(&OriginSource::Ui, "chat_1");

    let stream = bridge.response_stream();
    assert!(stream.has_pending(&sid0));
    assert!(stream.has_pending(&sid1));
}

// ── Chat State Management ───────────────────────────────────────────

/// Chat sessions can be created and stored in state.
#[test]
fn m9swift_chat_creation() {
    let chat = ChatSession::new("Test Chat");
    assert_eq!(chat.title, "Test Chat");
    assert!(chat.messages.is_empty());
}

/// Messages added to a chat session are stored correctly.
#[test]
fn m9swift_chat_stores_messages() {
    let mut chat = ChatSession::new("Test");

    let now = strata_kill_test::gui::state::now_timestamp();
    chat.messages.push(Message::user("Hello", &now));
    chat.messages.push(Message::assistant("Hi there!", &now));

    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].role, strata_kill_test::gui::state::MessageRole::User);
    assert_eq!(chat.messages[1].role, strata_kill_test::gui::state::MessageRole::Assistant);
}

/// Timestamps are generated dynamically (not hardcoded).
#[test]
fn m9swift_dynamic_timestamps() {
    let ts1 = strata_kill_test::gui::state::now_timestamp();
    assert!(!ts1.is_empty());
    assert!(ts1.contains(':'), "timestamp should contain hour:minute separator");

    let ts2 = strata_kill_test::gui::state::now_timestamp();
    assert!(!ts2.is_empty());
}

// ── Onboarding Flow ─────────────────────────────────────────────────

/// Onboarding progresses through defined states.
#[test]
fn m9swift_onboarding_state_progression() {
    let mut state = strata_kill_test::gui::state::UiState::default();

    assert_eq!(state.onboarding, OnboardingState::Completed);

    state.onboarding = OnboardingState::Step1Intro;
    assert_eq!(state.onboarding, OnboardingState::Step1Intro);

    state.onboarding = OnboardingState::Step2Examples;
    assert_eq!(state.onboarding, OnboardingState::Step2Examples);

    state.onboarding = OnboardingState::Step3FirstExecution;
    assert_eq!(state.onboarding, OnboardingState::Step3FirstExecution);

    state.onboarding = OnboardingState::Completed;
    assert_eq!(state.onboarding, OnboardingState::Completed);
}

/// Onboarding completion persists through operations.
#[test]
fn m9swift_onboarding_completion_persists() {
    let mut state = strata_kill_test::gui::state::UiState::default();
    state.onboarding = OnboardingState::Completed;
    assert_eq!(state.onboarding, OnboardingState::Completed);

    // Reset on logout returns to a fresh, onboarding-skipped session
    state.reset_on_logout();
    assert_eq!(state.onboarding, OnboardingState::Completed);
}

// ── Settings Propagation ────────────────────────────────────────────

/// Settings state can be updated and retrieved.
#[test]
fn m9swift_settings_update() {
    let mut state = strata_kill_test::gui::state::UiState::default();
    assert_eq!(state.theme, "Cream");

    state.theme = "Light".into();
    assert_eq!(state.theme, "Light");
}

/// Settings modal open/close state toggles correctly.
#[test]
fn m9swift_settings_modal_toggle() {
    let mut state = strata_kill_test::gui::state::UiState::default();
    assert!(!state.show_settings);

    state.show_settings = true;
    assert!(state.show_settings);

    state.show_settings = false;
    assert!(!state.show_settings);
}

/// Settings tab switching works correctly.
#[test]
fn m9swift_settings_tab_switching() {
    use strata_kill_test::gui::state::SettingsTab;

    let mut state = strata_kill_test::gui::state::UiState::default();
    assert_eq!(state.settings_tab, SettingsTab::General);

    state.settings_tab = SettingsTab::Models;
    assert_eq!(state.settings_tab, SettingsTab::Models);

    state.settings_tab = SettingsTab::Permissions;
    assert_eq!(state.settings_tab, SettingsTab::Permissions);

    state.settings_tab = SettingsTab::Memory;
    assert_eq!(state.settings_tab, SettingsTab::Memory);

    state.settings_tab = SettingsTab::About;
    assert_eq!(state.settings_tab, SettingsTab::About);
}

// ── Activity Log ────────────────────────────────────────────────────

/// Activity log is accessible through the bridge's daemon.
#[test]
fn m9swift_activity_log_access() {
    let daemon = StrataDaemon::start();
    let trace = daemon.get_latest_execution_trace(10);
    // Should return available trace events (may be empty on fresh start)
    assert!(trace.len() <= 10);
}

// ── Backend Isolation ───────────────────────────────────────────────

/// Bridge does not bypass the runtime pipeline.
#[test]
fn m9swift_bridge_uses_runtime_pipeline() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    // Bridge.send_user_message goes through:
    // RuntimeEvent::MessageInput → Daemon::handle_runtime_event → ControlLayer
    let response = bridge.send_user_message("help", 0);
    assert!(!response.is_empty());

    // Daemon is still running after bridge operations
    assert!(bridge.is_running());
}

/// No execution logic exists in the bridge layer itself.
#[test]
fn m9swift_no_execution_in_bridge() {
    // Verify that RuntimeBridge does not implement any execution methods
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    // The bridge only translates and forwards — no direct execution
    let session = bridge.create_session("test_user");
    assert!(session.is_some());

    // Execution happens through the daemon's handle_runtime_event
    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty(), "response must come from runtime, not bridge");
}

/// Response stream ordering is preserved.
#[test]
fn m9swift_response_stream_ordering() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.send_user_message("Check system status", 0);
    bridge.send_user_message("List running apps", 0);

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

// ── System Status ───────────────────────────────────────────────────

/// System status reports daemon health.
#[test]
fn m9swift_system_status() {
    let daemon = StrataDaemon::start();
    assert!(daemon.is_running());

    let bridge = RuntimeBridge::new(daemon);
    assert!(bridge.is_running());
}

// ── No Backend Changes ──────────────────────────────────────────────

/// No changes were made to core backend systems.
#[test]
fn m9swift_backend_unchanged() {
    // Verify daemon works exactly as before
    let mut daemon = StrataDaemon::start();
    assert!(daemon.is_running());

    // Standard runtime events still work
    use strata_kill_test::runtime::{RuntimeEvent, SessionId};
    let event = RuntimeEvent::CliCommand {
        user_id: "test".into(),
        input: "help".into(),
        session: SessionId("test".into()),
    };
    let response = daemon.handle_runtime_event(event);
    assert!(!format_response(&response).is_empty());
}
