// Trace Inspector Component
//
// Full detail view of a TraceSnapshot.
// Pure rendering — no recomputation, no derivation.

use crate::platform::observability::TraceSnapshot;

/// Render a complete trace inspection view.
pub fn render_trace_inspector(trace: &TraceSnapshot) -> String {
    let header = format!("── Trace: {} ─────────────────────────────────────\n", &trace.trace_id[..trace.trace_id.len().min(40)]);
    let mut out = String::new();
    out.push_str(&header);

    out.push_str(&format!("  Input:     {}\n", trace.raw_input));
    out.push_str(&format!("  Trace ID:  {}\n", trace.trace_id));
    out.push_str(&format!("  Events:    {}\n", trace.event_count));
    out.push_str(&format!("  Commands:  {}\n", trace.command_count));

    // Stages
    out.push_str("  Stages:\n");
    for stage in &trace.stages {
        let mark = if stage.status == "completed" { "✓" } else { "○" };
        out.push_str(&format!("    {}. {}  {}\n", stage.number, stage.name, mark));
    }

    // Policy summary
    let p = &trace.policy_summary;
    if p.total_events > 0 {
        out.push_str(&format!(
            "  Policy:    {} total, {} approved, {} rejected, {} modified, {} deferred\n",
            p.total_events, p.approved, p.rejected, p.modified, p.deferred
        ));
    }

    // Coherence
    let c = &trace.coherence_summary;
    out.push_str(&format!(
        "  Coherence: {} (score: {:.2})\n",
        if c.is_valid { "PASS" } else { "FAIL" },
        c.score
    ));

    // Memory
    let m = &trace.memory_summary;
    if m.update_counter > 0 {
        out.push_str(&format!("  Memory:    {} updates\n", m.update_counter));
    }

    // Goals
    out.push_str(&format!("  Goals:     {} active\n", trace.goal_summary.goal_count));

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::runtime::engine::PlatformRuntime;
    use crate::platform::runtime::types::KernelCall;
    use crate::platform::observability::TraceSnapshot;

    fn make_trace_snapshot() -> TraceSnapshot {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        TraceSnapshot::from_trace(trace)
    }

    #[test]
    fn test_render_trace_inspector_basic() {
        let trace = make_trace_snapshot();
        let output = render_trace_inspector(&trace);
        assert!(output.contains("Trace:"));
        assert!(output.contains("find nodes"));
        assert!(output.contains("Stages:"));
    }

    #[test]
    fn test_render_trace_inspector_all_stages() {
        let trace = make_trace_snapshot();
        let output = render_trace_inspector(&trace);
        for i in 1..=7 {
            assert!(output.contains(&format!("{}.", i)));
        }
    }

    #[test]
    fn test_render_trace_inspector_deterministic() {
        let trace = make_trace_snapshot();
        let a = render_trace_inspector(&trace);
        let b = render_trace_inspector(&trace);
        assert_eq!(a, b);
    }
}
