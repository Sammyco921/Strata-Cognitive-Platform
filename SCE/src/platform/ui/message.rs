use crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot;
use crate::platform::memory::snapshot::MemoryGraphSnapshot;

/// Roles in the chat interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiMessageRole {
    User,
    Assistant,
    System,
}

impl UiMessageRole {
    pub fn label(&self) -> &'static str {
        match self {
            UiMessageRole::User => "user",
            UiMessageRole::Assistant => "assistant",
            UiMessageRole::System => "system",
        }
    }
}

/// A single message in the UI chat history.
///
/// Messages are ordered by deterministic sequence ID, NOT by time.
/// Snapshots are optional — only included when debug visibility is enabled.
#[derive(Debug, Clone)]
pub struct UiMessage {
    pub role: UiMessageRole,
    pub content: String,
    pub sequence_id: u64,
    pub execution_summary: Option<ExecutionGraphSnapshot>,
    pub memory_summary: Option<MemoryGraphSnapshot>,
}

impl UiMessage {
    pub fn new_user(sequence_id: u64, content: String) -> Self {
        UiMessage {
            role: UiMessageRole::User,
            content,
            sequence_id,
            execution_summary: None,
            memory_summary: None,
        }
    }

    pub fn new_assistant(
        sequence_id: u64,
        content: String,
        execution_summary: Option<ExecutionGraphSnapshot>,
        memory_summary: Option<MemoryGraphSnapshot>,
    ) -> Self {
        UiMessage {
            role: UiMessageRole::Assistant,
            content,
            sequence_id,
            execution_summary,
            memory_summary,
        }
    }

    pub fn new_system(sequence_id: u64, content: String) -> Self {
        UiMessage {
            role: UiMessageRole::System,
            content,
            sequence_id,
            execution_summary: None,
            memory_summary: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_message() {
        let msg = UiMessage::new_user(0, "hello".into());
        assert_eq!(msg.role, UiMessageRole::User);
        assert_eq!(msg.content, "hello");
        assert_eq!(msg.sequence_id, 0);
        assert!(msg.execution_summary.is_none());
    }

    #[test]
    fn test_assistant_message() {
        let msg = UiMessage::new_assistant(1, "response".into(), None, None);
        assert_eq!(msg.role, UiMessageRole::Assistant);
        assert_eq!(msg.content, "response");
        assert_eq!(msg.sequence_id, 1);
    }

    #[test]
    fn test_system_message() {
        let msg = UiMessage::new_system(2, "system msg".into());
        assert_eq!(msg.role, UiMessageRole::System);
    }

    #[test]
    fn test_100_run_message_determinism() {
        let first = UiMessage::new_user(0, "test".into());
        for _ in 0..100 {
            let msg = UiMessage::new_user(0, "test".into());
            assert_eq!(msg.role, first.role);
            assert_eq!(msg.content, first.content);
            assert_eq!(msg.sequence_id, first.sequence_id);
        }
    }

    #[test]
    fn test_role_labels() {
        assert_eq!(UiMessageRole::User.label(), "user");
        assert_eq!(UiMessageRole::Assistant.label(), "assistant");
        assert_eq!(UiMessageRole::System.label(), "system");
    }
}
