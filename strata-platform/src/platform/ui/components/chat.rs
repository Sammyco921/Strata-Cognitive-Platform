// Chat Component
//
// Pure rendering of conversation history + ModelResponse.
// Accepts chat history and renders it as a scrollable transcript.
// No system state access, no interpretation logic.

use crate::platform::model::ModelResponse;

use super::super::state::{ChatEntry, ChatRole};

/// Render the full chat transcript.
/// Takes the current history and renders each entry in order.
pub fn render_chat(history: &[ChatEntry]) -> String {
    let divider = "── Chat ─────────────────────────────────────────────────\n";
    let mut out = String::new();
    out.push_str(divider);

    if history.is_empty() {
        out.push_str("  (no messages yet)\n");
        out.push_str("  Type a message to start chatting, or :help for commands.\n");
        return out;
    }

    for entry in history {
        match entry.role {
            ChatRole::User => {
                out.push_str(&format!("  You: {}\n", entry.content));
            }
            ChatRole::System => {
                out.push_str(&format!("  System: {}\n", entry.content));
            }
            ChatRole::Model => {
                // Word-wrap model responses for readability
                for line in entry.content.lines() {
                    out.push_str(&format!("  {}\n", line));
                }
            }
        }
    }

    out
}

/// Render a single ModelResponse as a chat entry.
/// Pure function — no side effects, no system access.
pub fn render_model_response(response: &ModelResponse) -> String {
    let mut out = String::new();
    match response.response_type {
        crate::platform::model::ResponseType::Answer => {
            out.push_str(&format!("  {}\n", response.content));
        }
        crate::platform::model::ResponseType::Clarification => {
            out.push_str(&format!("  {}\n", response.content));
        }
        crate::platform::model::ResponseType::Empty => {
            out.push_str(&format!("  {}\n", response.content));
        }
    }
    out
}

/// Render a divider line for visual separation.
pub fn render_divider() -> String {
    "─".repeat(68) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::model::{ModelResponse, ResponseType};

    #[test]
    fn test_render_chat_empty() {
        let output = render_chat(&[]);
        assert!(output.contains("no messages"));
    }

    #[test]
    fn test_render_chat_with_history() {
        let history = vec![
            ChatEntry { role: ChatRole::User, content: "hello".to_string() },
            ChatEntry { role: ChatRole::System, content: "System is ready.".to_string() },
        ];
        let output = render_chat(&history);
        assert!(output.contains("You: hello"));
        assert!(output.contains("System: System is ready."));
    }

    #[test]
    fn test_render_chat_deterministic() {
        let history = vec![
            ChatEntry { role: ChatRole::User, content: "status".to_string() },
        ];
        let a = render_chat(&history);
        let b = render_chat(&history);
        assert_eq!(a, b);
    }

    #[test]
    fn test_render_model_response_answer() {
        let response = ModelResponse {
            response_type: ResponseType::Answer,
            content: "The system has 3 traces.".to_string(),
            referenced_snapshots: vec![],
            confidence: 0.95,
        };
        let output = render_model_response(&response);
        assert!(output.contains("The system has 3 traces."));
    }

    #[test]
    fn test_render_divider_stable() {
        let a = render_divider();
        let b = render_divider();
        assert_eq!(a, b);
        assert!(a.contains("─"));
        assert!(a.ends_with('\n'));
    }
}
