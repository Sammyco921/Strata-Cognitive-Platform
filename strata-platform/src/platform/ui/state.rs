// UiState — UI-local state only.
//
// Contains ONLY:
// - active_session_id (UI selection, not platform state)
// - chat_history (UI-local transcript)
// - selected_trace_id (UI selection, not platform state)
// - view_mode (which component is displayed)
//
// Contains NO:
// - kernel state
// - runtime state
// - memory state
// - goal state
// - derived system logic

/// Current view mode of the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Chat,
    Session,
    Trace,
    Snapshot,
    Provider,
}

/// Role of a chat message sender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatRole {
    User,
    System,
    Model,
}

/// A single entry in the chat history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatEntry {
    pub role: ChatRole,
    pub content: String,
}

/// Pure UI-local state.
///
/// This struct holds ONLY presentation state — the data needed to
/// determine what to render. It does NOT hold any system state,
/// kernel state, or derived logic.
#[derive(Debug, Clone)]
pub struct UiState {
    /// Currently selected session in the UI (may differ from platform's active session).
    pub active_session_id: Option<String>,
    /// Local chat transcript (not stored in the platform).
    pub chat_history: Vec<ChatEntry>,
    /// Currently selected trace for inspection.
    pub selected_trace_id: Option<String>,
    /// Which view mode the UI is in.
    pub view_mode: ViewMode,
}

impl UiState {
    pub fn new() -> Self {
        UiState {
            active_session_id: None,
            chat_history: Vec::new(),
            selected_trace_id: None,
            view_mode: ViewMode::Chat,
        }
    }

    /// Create state with a pre-selected session.
    pub fn with_session(session_id: String) -> Self {
        UiState {
            active_session_id: Some(session_id),
            chat_history: Vec::new(),
            selected_trace_id: None,
            view_mode: ViewMode::Chat,
        }
    }

    /// Add a chat entry to the history.
    pub fn add_chat_entry(&mut self, role: ChatRole, content: String) {
        self.chat_history.push(ChatEntry { role, content });
    }

    /// Switch to a different view mode.
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_state_new() {
        let state = UiState::new();
        assert!(state.active_session_id.is_none());
        assert!(state.chat_history.is_empty());
        assert!(state.selected_trace_id.is_none());
        assert_eq!(state.view_mode, ViewMode::Chat);
    }

    #[test]
    fn test_ui_state_with_session() {
        let state = UiState::with_session("s1".to_string());
        assert_eq!(state.active_session_id, Some("s1".to_string()));
    }

    #[test]
    fn test_ui_state_add_chat_entry() {
        let mut state = UiState::new();
        state.add_chat_entry(ChatRole::User, "hello".to_string());
        assert_eq!(state.chat_history.len(), 1);
        assert_eq!(state.chat_history[0].content, "hello");
        assert_eq!(state.chat_history[0].role, ChatRole::User);
    }

    #[test]
    fn test_ui_state_set_view_mode() {
        let mut state = UiState::new();
        state.set_view_mode(ViewMode::Session);
        assert_eq!(state.view_mode, ViewMode::Session);
    }

    #[test]
    fn test_ui_state_default() {
        let state: UiState = Default::default();
        assert_eq!(state.view_mode, ViewMode::Chat);
    }
}
