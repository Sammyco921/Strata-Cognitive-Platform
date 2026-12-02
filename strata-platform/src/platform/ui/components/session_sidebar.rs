// Session Sidebar Component
//
// Pure rendering of session list from SessionSnapshots.
// No system state access — receives session data as input.
// Selection is UI-local state only.

use crate::platform::observability::SessionSnapshot;

/// Render a list of sessions with metadata.
/// `active_session_id` is the UI-local selection (not necessarily the
/// platform's active session).
pub fn render_session_sidebar(
    sessions: &[SessionSnapshot],
    active_session_id: Option<&str>,
) -> String {
    let divider = "── Sessions ────────────────────────────────────────────────\n";
    let mut out = String::new();
    out.push_str(divider);

    if sessions.is_empty() {
        out.push_str("  (no sessions)\n");
        out.push_str("  Run a command to create one.\n");
        return out;
    }

    for session in sessions {
        let indicator = match active_session_id {
            Some(id) if id == session.session_id => "▶",
            _ => " ",
        };
        let status = match session.status {
            crate::platform::session::types::SessionStatus::Active => "active",
            crate::platform::session::types::SessionStatus::Paused => "paused",
            crate::platform::session::types::SessionStatus::Closed => "closed",
        };
        out.push_str(&format!(
            "  {} {}  ({})  {} traces, {} commands\n",
            indicator, session.session_id, status, session.trace_count, session.command_count
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::observability::types::SCHEMA_VERSION;
    use crate::platform::session::types::SessionStatus;

    fn make_session(id: &str, status: SessionStatus, traces: usize, cmds: u64) -> SessionSnapshot {
        SessionSnapshot {
            schema_version: SCHEMA_VERSION,
            session_id: id.to_string(),
            status,
            command_count: cmds,
            trace_count: traces,
            last_trace_id: String::new(),
            last_input: String::new(),
            memory_snapshot: None,
            goal_snapshot: None,
            goal_snapshots: vec![],
            memory_snapshots: vec![],
        }
    }

    #[test]
    fn test_render_empty() {
        let output = render_session_sidebar(&[], None);
        assert!(output.contains("no sessions"));
    }

    #[test]
    fn test_render_single_session() {
        let sessions = vec![make_session("s1", SessionStatus::Active, 3, 2)];
        let output = render_session_sidebar(&sessions, Some("s1"));
        assert!(output.contains("s1"));
        assert!(output.contains("active"));
        assert!(output.contains("3 traces"));
        assert!(output.contains("▶"));
    }

    #[test]
    fn test_render_multiple_sessions() {
        let sessions = vec![
            make_session("s1", SessionStatus::Active, 3, 2),
            make_session("s2", SessionStatus::Active, 1, 1),
        ];
        let output = render_session_sidebar(&sessions, Some("s2"));
        assert!(output.contains("s1"));
        assert!(output.contains("s2"));
        // s2 should have the active indicator
        let lines: Vec<&str> = output.lines().collect();
        let has_s2_active = lines.iter().any(|l| l.contains("▶") && l.contains("s2"));
        assert!(has_s2_active);
    }

    #[test]
    fn test_render_deterministic() {
        let sessions = vec![make_session("s1", SessionStatus::Active, 3, 2)];
        let a = render_session_sidebar(&sessions, Some("s1"));
        let b = render_session_sidebar(&sessions, Some("s1"));
        assert_eq!(a, b);
    }
}
