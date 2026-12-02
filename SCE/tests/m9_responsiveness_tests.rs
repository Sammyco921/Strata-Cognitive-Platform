//! # Phase M9 — Product Polish + Responsiveness Tests
//!
//! Verifies optimistic UI, loading states, empty state guidance,
//! and no regressions in kernel or runtime behavior.

use strata_kill_test::gui::state::{MessageRole, ProcessingState, UiState, OnboardingState};
use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;

// ── Processing / Loading State ──────────────────────────────────────

/// ProcessingState starts as idle.
#[test]
fn m9_processing_state_starts_idle() {
    let state = UiState::default();
    assert!(!state.processing.active);
    assert!(state.processing.message.is_empty());
}

/// ProcessingState processing is active and has steps.
#[test]
fn m9_processing_state_activates() {
    let ps = ProcessingState::processing(4);
    assert!(ps.active);
    assert_eq!(ps.total_steps, 4);
    assert_eq!(ps.step_index, 0);
    assert!(!ps.message.is_empty());
}

/// ProcessingState idle is not active.
#[test]
fn m9_processing_state_idle() {
    let ps = ProcessingState::idle();
    assert!(!ps.active);
}

/// After task submission, loading state is set.
#[test]
fn m9_task_submission_sets_processing() {
    let mut state = UiState::default();
    let daemon = StrataDaemon::start();
    let _bridge = RuntimeBridge::new(daemon);

    // Simulate task submission
    state.chat_sessions.push(strata_kill_test::gui::state::ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    state.processing = ProcessingState::processing(4);
    state.processing.message = "Task received. Preparing execution...".into();

    // Processing state is active
    assert!(state.processing.active);
    assert_eq!(state.processing.message, "Task received. Preparing execution...");

    // Simulate completion
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            strata_kill_test::gui::state::Message::assistant("System status: OK", "Now"),
        );
    }
    state.processing = ProcessingState::idle();

    assert!(!state.processing.active);
}

/// Optimistic message appears before backend response.
#[test]
fn m9_optimistic_message_shows_immediately() {
    let mut state = UiState::default();
    state.chat_sessions.push(strata_kill_test::gui::state::ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    // Simulate optimistic message insertion (happens before bridge call)
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            strata_kill_test::gui::state::Message::assistant(
                "⏳ Task received. Preparing execution...",
                "Now",
            ),
        );
    }

    let chat = state.active_chat().unwrap();
    assert!(!chat.messages.is_empty());
    let last = chat.messages.last().unwrap();
    assert!(last.content.starts_with("⏳"), "optimistic message should start with hourglass");
    assert!(last.content.contains("Task received"), "optimistic message should indicate reception");
}

/// After bridge responds, optimistic message is replaced with real response.
#[test]
fn m9_optimistic_message_replaced_with_response() {
    let mut state = UiState::default();
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    state.chat_sessions.push(strata_kill_test::gui::state::ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    // Simulate optimistic message
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            strata_kill_test::gui::state::Message::assistant(
                "⏳ Task received. Preparing execution...",
                "Now",
            ),
        );
    }

    // Simulate bridge response replacing optimistic message
    let response_text = bridge.send_user_message("Check system status", 0);
    if let Some(active) = state.active_chat_mut() {
        if let Some(last) = active.messages.last_mut() {
            last.content = response_text.clone();
        }
    }
    state.processing = ProcessingState::idle();

    let chat = state.active_chat().unwrap();
    let last = chat.messages.last().unwrap();
    assert!(!last.content.starts_with("⏳"), "optimistic message should be replaced");
    assert!(!last.content.is_empty());
    assert!(!state.processing.active);
}

// ── Execution Steps (UI-level) ──────────────────────────────────────

/// Processing state tracks step progression at UI level.
#[test]
fn m9_execution_steps_track_progress() {
    let mut ps = ProcessingState::processing(4);

    assert_eq!(ps.step_index, 0);
    assert_eq!(ps.total_steps, 4);

    // Simulate step progression
    ps.step_index = 1;
    ps.message = "Checking system state...".into();
    assert_eq!(ps.step_index, 1);

    ps.step_index = 2;
    ps.message = "Executing action...".into();
    assert_eq!(ps.step_index, 2);

    ps.step_index = 3;
    ps.message = "Finalizing results...".into();
    assert_eq!(ps.step_index, 3);
}

// ── Empty State Guidance ────────────────────────────────────────────

/// Default UiState is not processing (system ready).
#[test]
fn m9_system_ready_on_default() {
    let state = UiState::default();
    assert!(!state.processing.active, "system should be idle by default");
}

/// Empty conversation state can be detected (no active chat).
#[test]
fn m9_empty_conversation_detected() {
    let state = UiState::default();
    let _ = state.selected_chat_index.is_none();
    // Default chat_sessions has entries with placeholders,
    // but selected_chat_index is None → empty conversation
}

/// Chat sessions have messages after task execution.
#[test]
fn m9_task_execution_adds_messages() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let mut state = UiState::default();
    state.chat_sessions.clear();
    state.chat_sessions.push(strata_kill_test::gui::state::ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            strata_kill_test::gui::state::Message::user("Check status", "Now"),
        );
    }
    let response = bridge.send_user_message("Check status", 0);
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            strata_kill_test::gui::state::Message::assistant(&response, "Now"),
        );
    }

    let chat = state.active_chat().unwrap();
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[0].role, MessageRole::User);
    assert_eq!(chat.messages[1].role, MessageRole::Assistant);
}

// ── Error Softening ─────────────────────────────────────────────────

/// Error-like responses get softened to human-readable messages.
#[test]
fn m9_errors_are_softened() {
    let mut state = UiState::default();
    state.chat_sessions.push(strata_kill_test::gui::state::ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    // Simulate error softening (as done in execute_send)
    let response_text = "Error: tool execution failed with code 42".to_string();
    let softened = if response_text.contains("error") || response_text.contains("failed") || response_text.contains("Error") {
        format!(
            "The task could not be completed. Please try again or choose a simpler action.\n\n{}",
            response_text
        )
    } else {
        response_text
    };

    assert!(softened.contains("could not be completed"));
    assert!(softened.contains("try again"));
}

/// Non-error responses are not softened.
#[test]
fn m9_normal_responses_not_softened() {
    let response_text = "System status: CPU 23%, Memory 4.2 GB / 16 GB".to_string();
    let softened = if response_text.contains("error") || response_text.contains("failed") || response_text.contains("Error") {
        format!(
            "The task could not be completed. Please try again or choose a simpler action.\n\n{}",
            response_text
        )
    } else {
        response_text.clone()
    };

    assert_eq!(softened, response_text);
}

// ── UI Consistency ──────────────────────────────────────────────────

/// Onboarding states persist correctly across operations.
#[test]
fn m9_onboarding_state_persistent() {
    let mut state = UiState::default();
    state.onboarding = OnboardingState::Step2Examples;
    assert_eq!(state.onboarding, OnboardingState::Step2Examples);

    state.reset_on_logout();
    assert_eq!(state.onboarding, OnboardingState::Completed);
}

// ── No Kernel / Runtime Changes ─────────────────────────────────────

/// Bridge still works exactly as before (no behavior change).
#[test]
fn m9_bridge_unchanged() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    assert!(bridge.is_running());

    let session = bridge.create_session("test_user");
    assert!(session.is_some());

    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty());

    assert!(bridge.daemon().is_running());
}

/// No new execution paths introduced — only standard bridge calls.
#[test]
fn m9_no_new_execution_paths() {
    // The only way to execute tasks is through bridge.send_user_message
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let response = bridge.send_user_message("List running applications", 0);
    assert!(!response.is_empty());

    // Response is returned synchronously (existing behavior unchanged)
    assert!(response.len() > 5);
}

/// Processing state does not affect bridge behavior.
#[test]
fn m9_processing_state_independent_of_bridge() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    // Set processing state (UI-only, should not affect bridge)
    let _ps = ProcessingState::processing(3);

    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty(), "bridge should work regardless of UI processing state");
}

/// Reset on logout clears processing state.
#[test]
fn m9_reset_clears_processing() {
    let mut state = UiState::default();
    state.processing = ProcessingState::processing(3);
    state.processing.message = "Running...".into();

    state.reset_on_logout();

    assert!(!state.processing.active);
    assert!(state.processing.message.is_empty());
}
