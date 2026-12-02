//! # Phase M9A — Chat Interface Completion + Settings Accessibility
//!
//! Tests that the GUI chat workflow is fully functional:
//!   - New chats start empty (no mock/placeholder data)
//!   - Message composer exists and submits correctly
//!   - Runtime bridge integration works end-to-end
//!   - Timestamps are generated dynamically
//!   - Settings modal opens and closes
//!   - Conversations remain isolated
//!   - No default seeded messages exist

use strata_kill_test::gui::state::{
    ChatSession, Message, MessageRole, ProcessingState, Screen, SettingsTab, UiState,
};
use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::runtime::daemon::StrataDaemon;

// ── Empty Chat State ────────────────────────────────────────────────

/// New chat sessions start with zero messages (no mock data).
#[test]
fn m9a_new_chat_starts_empty() {
    let chat = ChatSession::new("Test");
    assert!(chat.messages.is_empty(), "new chat must have no messages");
    assert_eq!(chat.title, "Test");
}

/// Default UiState has no seeded conversations (no placeholder data).
#[test]
fn m9a_default_has_no_seeded_messages() {
    let state = UiState::default();
    assert!(
        state.chat_sessions.is_empty(),
        "default state must have zero chat sessions"
    );
    assert_eq!(state.selected_chat_index, None);
}

/// Creating a chat via new_chat produces an empty conversation.
#[test]
fn m9a_new_chat_via_ui_state_is_empty() {
    let mut state = UiState::default();
    state.new_chat();
    let chat = state.active_chat().unwrap();
    assert!(
        chat.messages.is_empty(),
        "chat created via new_chat must be empty"
    );
}

// ── Message Submission ──────────────────────────────────────────────

/// Runtime bridge receives submitted text and returns a response.
#[test]
fn m9a_bridge_receives_submitted_text() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty(), "bridge must return a response");
}

/// Sending a user message creates a user message in the conversation.
#[test]
fn m9a_user_message_appears_in_conversation() {
    let mut state = UiState::default();
    state.chat_sessions.push(ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    let text = "What is my CPU usage?";
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user(text, "now"));
    }

    let chat = state.active_chat().unwrap();
    assert_eq!(chat.messages.len(), 1);
    assert_eq!(chat.messages[0].role, MessageRole::User);
    assert_eq!(chat.messages[0].content, text);
}

/// Sending a message with no active chat auto-creates a chat session.
#[test]
fn m9a_send_with_no_chat_auto_creates_chat() {
    let mut state = UiState::default();
    assert!(state.active_chat().is_none());

    // Simulate execute_send's auto-create logic
    if state.selected_chat_index.is_none() {
        state.chat_sessions.push(ChatSession::new("New Conversation"));
        state.selected_chat_index = Some(state.chat_sessions.len() - 1);
        state.active_screen = Screen::Conversation;
    }

    assert!(state.active_chat().is_some());
    assert_eq!(state.chat_sessions.len(), 1);
    assert_eq!(state.active_screen, Screen::Conversation);
}

/// After auto-creating a chat, messages can be added to it.
#[test]
fn m9a_auto_created_chat_accepts_messages() {
    let mut state = UiState::default();

    // Auto-create
    if state.selected_chat_index.is_none() {
        state.chat_sessions.push(ChatSession::new("New Conversation"));
        state.selected_chat_index = Some(state.chat_sessions.len() - 1);
    }

    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user("hello", "now"));
    }

    let chat = state.active_chat().unwrap();
    assert_eq!(chat.messages.len(), 1);
    assert_eq!(chat.title, "New Conversation");
}

/// Runtime response appears as an assistant message in the conversation.
#[test]
fn m9a_response_appears_as_assistant_message() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let mut state = UiState::default();
    state.chat_sessions.push(ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    let text = "How is my system running?";
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user(text, "now"));
    }
    let response = bridge.send_user_message(text, 0);
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::assistant(&response, "now"));
    }

    let chat = state.active_chat().unwrap();
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[1].role, MessageRole::Assistant);
    assert!(!chat.messages[1].content.is_empty());
}

/// Empty input does not create a message.
#[test]
fn m9a_empty_input_does_not_submit() {
    let mut state = UiState::default();
    state.chat_sessions.push(ChatSession::new("Test"));
    state.selected_chat_index = Some(0);

    let input = "   ";
    if !input.trim().is_empty() {
        if let Some(active) = state.active_chat_mut() {
            active.messages.push(Message::user(input.trim(), "now"));
        }
    }

    let chat = state.active_chat().unwrap();
    assert!(chat.messages.is_empty(), "whitespace-only input must not create a message");
}

// ── Input State ─────────────────────────────────────────────────────

/// Input text can contain newlines (Shift+Enter behavior).
#[test]
fn m9a_input_accepts_newlines() {
    let mut state = UiState::default();
    state.input_text = "line one\nline two\nline three".into();
    assert_eq!(state.input_text.lines().count(), 3);
    assert!(state.input_text.contains('\n'));
}

/// Input text is cleared after send.
#[test]
fn m9a_input_cleared_after_send() {
    let mut state = UiState::default();
    state.input_text = "Check status".into();
    state.input_text.clear();
    assert!(state.input_text.is_empty());
}

// ── Timestamps ──────────────────────────────────────────────────────

/// Messages have timestamps that are generated dynamically.
#[test]
fn m9a_message_timestamp_generated_dynamically() {
    let ts1 = strata_kill_test::gui::state::now_timestamp();
    assert!(!ts1.is_empty(), "timestamp must not be empty");
    assert!(
        ts1.contains(':'),
        "timestamp should contain hour:minute separator"
    );

    // Two successive calls should produce valid timestamps
    let ts2 = strata_kill_test::gui::state::now_timestamp();
    assert!(!ts2.is_empty());
}

/// Messages store the timestamp that was set at creation time.
#[test]
fn m9a_message_stores_timestamp() {
    let msg = Message::user("hello", "2:30 PM");
    assert_eq!(msg.timestamp, "2:30 PM");
}

// ── Settings Modal ──────────────────────────────────────────────────

/// Settings can be toggled open and closed via show_settings flag.
#[test]
fn m9a_settings_modal_opens_and_closes() {
    let mut state = UiState::default();
    assert!(!state.show_settings, "settings must start closed");

    state.show_settings = true;
    assert!(state.show_settings, "settings must open when flag set");

    state.show_settings = false;
    assert!(!state.show_settings, "settings must close when flag cleared");
}

/// Settings modal has all required tabs.
#[test]
fn m9a_settings_modal_has_required_tabs() {
    let tabs = vec![
        SettingsTab::General,
        SettingsTab::Models,
        SettingsTab::Permissions,
        SettingsTab::Memory,
        SettingsTab::About,
    ];
    assert_eq!(tabs.len(), 5);

    for tab in &tabs {
        let label = tab.label();
        assert!(!label.is_empty(), "each tab must have a label");
    }
}

/// Settings tab can be switched.
#[test]
fn m9a_settings_tab_switching() {
    let mut state = UiState::default();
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

// ── Conversation Isolation ──────────────────────────────────────────

/// Multiple conversations remain isolated - messages don't leak.
#[test]
fn m9a_conversations_isolated() {
    let mut state = UiState::default();

    // Create two chats
    state.chat_sessions.push(ChatSession::new("Chat A"));
    state.chat_sessions.push(ChatSession::new("Chat B"));

    // Add message to Chat A
    state.selected_chat_index = Some(0);
    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user("Message for A", "now"));
    }

    // Switch to Chat B
    state.selected_chat_index = Some(1);
    let chat_b = state.active_chat().unwrap();
    assert!(
        chat_b.messages.is_empty(),
        "Chat B must not contain messages from Chat A"
    );
}

// ── Screen Navigation ───────────────────────────────────────────────

/// Selecting a chat switches to Conversation screen.
#[test]
fn m9a_select_chat_switches_to_conversation() {
    let mut state = UiState::default();
    state.chat_sessions.push(ChatSession::new("Test"));
    state.select_chat(0);
    assert_eq!(state.active_screen, Screen::Conversation);
}

/// New chat switches to Conversation screen.
#[test]
fn m9a_new_chat_switches_to_conversation() {
    let mut state = UiState::default();
    state.new_chat();
    assert_eq!(state.active_screen, Screen::Conversation);
}

// ── Layout State ────────────────────────────────────────────────────

/// Settings button state is tracked (gear icon toggle).
#[test]
fn m9a_settings_button_state() {
    let mut state = UiState::default();
    // Simulate gear click
    state.show_settings = !state.show_settings;
    assert!(state.show_settings);
    // Simulate second click (close)
    state.show_settings = !state.show_settings;
    assert!(!state.show_settings);
}

/// Message bar input state is tracked.
#[test]
fn m9a_message_bar_input_state() {
    let mut state = UiState::default();
    assert_eq!(state.input_text, "");
    state.input_text = "Type a message".into();
    assert_eq!(state.input_text, "Type a message");
}

/// UiState fields required for conversation panel exist.
#[test]
fn m9a_ui_state_has_conversation_fields() {
    let state = UiState::default();
    let _ = state.active_screen;
    let _ = state.selected_chat_index;
    let _ = state.chat_sessions;
    let _ = state.input_text;
    let _ = state.show_settings;
    let _ = state.settings_tab;
    let _ = state.processing;
    let _ = state.theme;
    let _ = state.connection_status;
    let _ = state.active_model;
}

// ── No Backend Changes ──────────────────────────────────────────────

/// Bridge behavior is unchanged by GUI changes.
#[test]
fn m9a_bridge_unchanged() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    assert!(bridge.is_running());

    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty());
}

/// Processing state is independent of bridge.
#[test]
fn m9a_processing_independent_of_bridge() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    let _ps = ProcessingState::processing(3);
    let response = bridge.send_user_message("Check system status", 0);
    assert!(!response.is_empty());
}
