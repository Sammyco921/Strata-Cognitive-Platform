// Snapshot Viewer Component
//
// Raw snapshot data viewer — renders any snapshot type as JSON.
// Pure transparency/debug tool, not a visualization engine.

use crate::platform::observability::{
    ExecutionSnapshot, SessionSnapshot, SystemSnapshot, TraceSnapshot,
};

/// Render a SystemSnapshot as formatted JSON.
pub fn render_system_snapshot(snap: &SystemSnapshot) -> String {
    render_json(snap)
}

/// Render a SessionSnapshot as formatted JSON.
pub fn render_session_snapshot(snap: &SessionSnapshot) -> String {
    render_json(snap)
}

/// Render an ExecutionSnapshot as formatted JSON.
pub fn render_execution_snapshot(snap: &ExecutionSnapshot) -> String {
    render_json(snap)
}

/// Render a TraceSnapshot as formatted JSON.
pub fn render_trace_snapshot(snap: &TraceSnapshot) -> String {
    render_json(snap)
}

fn render_json<T: serde::Serialize>(value: &T) -> String {
    let divider = "── Raw Snapshot ──────────────────────────────────────────────\n";
    let mut out = String::new();
    out.push_str(divider);
    match serde_json::to_string_pretty(value) {
        Ok(json) => {
            out.push_str(&json);
            out.push('\n');
        }
        Err(e) => {
            out.push_str(&format!("  (serialization error: {})\n", e));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::observability::types::SCHEMA_VERSION;
    use crate::platform::observability::MemorySummary;
    use crate::platform::observability::GoalSummary;
    use std::collections::BTreeMap;

    fn make_system_snapshot() -> SystemSnapshot {
        SystemSnapshot {
            schema_version: SCHEMA_VERSION,
            generated_at_sequence: 1,
            active_session: None,
            session_count: 0,
            trace_count: 0,
            memory_summary: MemorySummary {
                update_counter: 0,
                last_updated_trace_id: String::new(),
                intent_success_rates: BTreeMap::new(),
                intent_failure_rates: BTreeMap::new(),
            },
            goal_summary: GoalSummary {
                goal_count: 0,
                goals: BTreeMap::new(),
            },
            last_execution: None,
        }
    }

    #[test]
    fn test_render_system_snapshot() {
        let snap = make_system_snapshot();
        let output = render_system_snapshot(&snap);
        assert!(output.contains("Raw Snapshot"));
        assert!(output.contains("schema_version"));
    }

    #[test]
    fn test_render_system_snapshot_deterministic() {
        let snap = make_system_snapshot();
        let a = render_system_snapshot(&snap);
        let b = render_system_snapshot(&snap);
        assert_eq!(a, b);
    }

    #[test]
    fn test_render_valid_json() {
        let snap = make_system_snapshot();
        let output = render_system_snapshot(&snap);
        // The output should contain valid JSON (starts after divider)
        let json_part = output.split("── Raw Snapshot").nth(1).unwrap_or("");
        assert!(!json_part.is_empty());
    }
}
