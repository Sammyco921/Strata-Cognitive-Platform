//! Durable persistence for GUI chat sessions.
//!
//! Chats are saved to a small JSON file in the user's application-support
//! directory so conversations survive relaunch. The kernel/runtime state is
//! intentionally **not** persisted here — only user-facing chat history.

use std::path::PathBuf;

use crate::gui::state::ChatSession;

/// Resolve the on-disk path for the chat history file.
fn chats_path() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let dir = PathBuf::from(home).join("Library/Application Support/Strata");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("chats.json");
    }
    std::env::temp_dir().join("strata_chats.json")
}

/// Persist chat sessions to disk. Writes atomically via a temp file + rename.
pub fn save_chats(sessions: &[ChatSession]) {
    save_chats_to(&chats_path(), sessions);
}

/// Persist chat sessions to a specific path (testable).
pub fn save_chats_to(path: &std::path::Path, sessions: &[ChatSession]) {
    let json = match serde_json::to_string(sessions) {
        Ok(j) => j,
        Err(_) => return,
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Load persisted chat sessions. Returns an empty list on any error.
pub fn load_chats() -> Vec<ChatSession> {
    load_chats_from(&chats_path())
}

/// Load persisted chat sessions from a specific path (testable).
pub fn load_chats_from(path: &std::path::Path) -> Vec<ChatSession> {
    match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Remove the persisted chat history.
pub fn clear_chats() {
    let _ = std::fs::remove_file(chats_path());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::state::{ChatSession, Message};

    fn unique_temp() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "strata_persist_test_{}_{}.json",
            std::process::id(),
            n
        ))
    }

    #[test]
    fn save_and_load_roundtrip() {
        let path = unique_temp();
        let mut sessions = vec![ChatSession::new("First")];
        sessions[0].messages.push(Message::user("hi", "10:00 AM"));
        sessions[0]
            .messages
            .push(Message::assistant("hello", "10:01 AM"));
        sessions.push(ChatSession::new("Second"));

        save_chats_to(&path, &sessions);
        let loaded = load_chats_from(&path);

        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].title, "First");
        assert_eq!(loaded[0].messages.len(), 2);
        assert_eq!(loaded[0].messages[0].content, "hi");
        assert_eq!(loaded[1].title, "Second");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_missing_returns_empty() {
        let path = unique_temp();
        assert!(load_chats_from(&path).is_empty());
    }

    #[test]
    fn load_corrupt_returns_empty() {
        let path = unique_temp();
        std::fs::write(&path, "{ not valid json").unwrap();
        assert!(load_chats_from(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_empty_roundtrips_to_empty() {
        let path = unique_temp();
        save_chats_to(&path, &[]);
        assert!(load_chats_from(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }
}