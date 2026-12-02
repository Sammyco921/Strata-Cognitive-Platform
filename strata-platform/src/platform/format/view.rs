use std::fmt::Write;

use crate::platform::observability::{ExecutionSnapshot, SystemSnapshot, TraceSnapshot};
use crate::platform::runtime::kernel_bridge::{
    CoherenceReport, ExecutionPlanResult, GoalEvaluation, GoalState, MemorySnapshot,
    PolicyDecision, PolicyEvaluationResult, PolicyStatus, ProposedEventSequence,
    SemanticResponse, TraceRecord,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputVerbosity {
    Minimal,
    Normal,
    Verbose,
}

// ── Helpers ──────────────────────────────────────────────────────────

fn divider(label: &str) -> String {
    let dashes = 60usize.saturating_sub(label.len() + 2);
    format!("── {} {}", label, "─".repeat(dashes))
}

fn format_btreemap(map: &std::collections::BTreeMap<String, String>) -> String {
    if map.is_empty() {
        return "(none)".to_string();
    }
    map.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(", ")
}

// ── 0. Trace List (from session + trace data) ───────────────────────

pub fn format_trace_list(
    session_name: Option<&str>,
    traces: &[TraceSnapshot],
) -> String {
    let mut out = String::new();
    match session_name {
        Some(name) => {
            out.push_str(&format!("Session: {} ({} traces)\n", name, traces.len()));
            for (i, trace) in traces.iter().enumerate() {
                let intent = &trace.trace_record.semantic_response.intent;
                out.push_str(&format!("  {}. {}  input: {}  intent: {:?}\n",
                    i + 1, trace.trace_id, trace.raw_input, intent.intent_type));
            }
        }
        None => {
            if traces.is_empty() {
                return "No traces (no active session and no runtime traces)".to_string();
            }
            out.push_str(&format!("Runtime traces (no active session): {} total\n", traces.len()));
            for (i, trace) in traces.iter().enumerate() {
                let intent = &trace.trace_record.semantic_response.intent;
                out.push_str(&format!("  {}. {}  input: {}  intent: {:?}\n",
                    i + 1, trace.trace_id, trace.raw_input, intent.intent_type));
            }
        }
    }
    out
}

// ── 1. System Status (from SystemSnapshot) ───────────────────────────

pub fn format_system_status(snapshot: &SystemSnapshot, verbosity: OutputVerbosity) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("System Status")).unwrap();

    let session_label = snapshot.active_session.as_ref().map(|s| s.session_id.as_str()).unwrap_or("(no active session)");
    let trace_count = snapshot.trace_count;
    let history_count = snapshot.active_session.as_ref().map(|s| s.command_count as usize).unwrap_or(0);
    write!(s, "  Session:     {} ({} traces, {} commands)\n", session_label, trace_count, history_count).unwrap();

    if let Some(ref exec) = snapshot.last_execution {
        write!(s, "  Last Trace:  {}\n", exec.trace_id).unwrap();
        write!(s, "  Last Input:  {}\n", exec.raw_input).unwrap();
    }

    match verbosity {
        OutputVerbosity::Minimal => {}
        OutputVerbosity::Normal | OutputVerbosity::Verbose => {
            if let Some(ref exec) = snapshot.last_execution {
                write!(s, "\n{}", format_goal_state(&exec.updated_goal_state)).unwrap();
                if verbosity == OutputVerbosity::Verbose {
                    write!(s, "\n{}", format_memory(&exec.memory_snapshot)).unwrap();
                }
            } else {
                write!(s, "\n{}", format_goal_state(&GoalState { goals: std::collections::BTreeMap::new() })).unwrap();
            }
        }
    }
    s
}

// ── 2. Trace Inspection (from TraceSnapshot) ─────────────────────────

pub fn format_inspect_trace(snapshot: &TraceSnapshot) -> String {
    let trace = &snapshot.trace_record;
    let mut s = String::new();
    write!(s, "{}\n", divider("Trace Report")).unwrap();
    write!(s, "  Trace ID:    {}\n", trace.trace_id).unwrap();
    write!(s, "  Raw Input:   {}\n", trace.raw_input).unwrap();
    write!(s, "  Intent:      {:?}\n", trace.semantic_response.intent.intent_type).unwrap();
    write!(s, "  Confidence:  {:.2}\n", trace.semantic_response.intent.confidence).unwrap();
    write!(s, "  Explanation: {}\n", trace.semantic_response.explanation).unwrap();

    let stage_labels = [
        ("Semantic Interpretation", "1"),
        ("Event Translation",       "2"),
        ("Policy Evaluation",       "3"),
        ("Execution",               "4"),
        ("Coherence Check",         "5"),
        ("Memory Update",           "6"),
        ("Goal Evaluation",         "7"),
    ];
    write!(s, "\n{}", divider("Execution Timeline")).unwrap();
    for (label, num) in &stage_labels {
        write!(s, "\n    Stage {}. {}", num, label).unwrap();
    }

    write!(s, "\n\n{}", format_semantic(&trace.semantic_response)).unwrap();
    write!(s, "{}", format_event_sequence(&trace.proposed_sequence)).unwrap();
    write!(s, "{}", format_policy_result(&trace.policy_result)).unwrap();
    write!(s, "{}", format_execution(&trace.execution_result)).unwrap();

    write!(s, "{}", divider("Execution Plan")).unwrap();
    write!(s, "  Commands planned: {}\n", trace.execution_plan.commands.len()).unwrap();
    for (i, cmd) in trace.execution_plan.commands.iter().enumerate() {
        write!(s, "    {}. {} (id: {})\n", i + 1, cmd.command_type, cmd.id).unwrap();
    }

    let ok = trace.execution_result.results.iter().filter(|r| r.success).count();
    let fail = trace.execution_result.results.iter().filter(|r| !r.success).count();
    write!(s, "\n{}", divider("Execution Summary")).unwrap();
    write!(s, "  Results: {} ok, {} failed\n", ok, fail).unwrap();
    write!(s, "  Total events proposed: {}\n", trace.proposed_sequence.events.len()).unwrap();

    s
}

// ── 3. Run Output (from ExecutionSnapshot) ───────────────────────────

pub fn format_run_output(snapshot: &ExecutionSnapshot, verbosity: OutputVerbosity) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Execution Result")).unwrap();
    write!(s, "  Trace ID:    {}\n", snapshot.trace_id).unwrap();
    write!(s, "  Input:       {}\n", snapshot.raw_input).unwrap();
    write!(s, "  Stages:      {}\n", snapshot.stage_count).unwrap();

    match verbosity {
        OutputVerbosity::Minimal => {
            let approved = snapshot.policy_result.decisions.iter().filter(|d| d.status == PolicyStatus::Approved).count();
            let rejected = snapshot.policy_result.decisions.iter().filter(|d| d.status == PolicyStatus::Rejected).count();
            write!(s, "  Result:      {} approved, {} rejected\n", approved, rejected).unwrap();
            write!(s, "  Explanation: {}\n", snapshot.trace_record.semantic_response.explanation).unwrap();
        }
        OutputVerbosity::Normal => {
            write!(s, "\n{}", format_semantic(&snapshot.trace_record.semantic_response)).unwrap();
            write!(s, "{}", format_event_sequence(&snapshot.event_sequence)).unwrap();
            write!(s, "{}", format_policy_result(&snapshot.policy_result)).unwrap();
            write!(s, "{}", format_execution(&snapshot.execution_result)).unwrap();
            write!(s, "{}", format_coherence(&snapshot.coherence_report)).unwrap();
        }
        OutputVerbosity::Verbose => {
            write!(s, "\n{}", format_semantic(&snapshot.trace_record.semantic_response)).unwrap();
            write!(s, "{}", format_event_sequence(&snapshot.event_sequence)).unwrap();
            write!(s, "{}", format_policy_decision(&snapshot.policy_decision)).unwrap();
            write!(s, "{}", format_policy_result(&snapshot.policy_result)).unwrap();
            write!(s, "{}", format_execution(&snapshot.execution_result)).unwrap();
            write!(s, "{}", format_trace(&snapshot.trace_record)).unwrap();
            write!(s, "{}", format_coherence(&snapshot.coherence_report)).unwrap();
            write!(s, "{}", format_memory(&snapshot.memory_snapshot)).unwrap();
            if !snapshot.goal_evaluations.is_empty() {
                write!(s, "{}", format_goal_evaluations(&snapshot.goal_evaluations)).unwrap();
            }
            write!(s, "{}", format_goal_state(&snapshot.updated_goal_state)).unwrap();
        }
    }
    s
}

// ── 4. Replay Output (from ExecutionSnapshot) ────────────────────────

pub fn format_replay_output(snapshot: &ExecutionSnapshot, matches: bool) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Replay Result")).unwrap();
    write!(s, "  Trace ID:    {}\n", snapshot.trace_id).unwrap();
    write!(s, "  Determinism: {}\n", if matches { "CONFIRMED" } else { "MISMATCH" }).unwrap();
    write!(s, "  Input:       {}\n", snapshot.raw_input).unwrap();
    write!(s, "  Stages:      {}\n", snapshot.stage_count).unwrap();
    write!(s, "  Explanation: {}\n", snapshot.trace_record.semantic_response.explanation).unwrap();
    s
}

// ── 5. Stage Formatters (internal, consume kernel types) ─────────────

pub fn format_semantic(response: &SemanticResponse) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Semantic Interpretation")).unwrap();
    write!(s, "  Intent:      {:?}\n", response.intent.intent_type).unwrap();
    write!(s, "  Confidence:  {:.2}\n", response.intent.confidence).unwrap();
    write!(s, "  Entities:    {}\n", format_btreemap(&response.intent.extracted_entities)).unwrap();
    write!(s, "  Properties:  {}\n", format_btreemap(&response.intent.extracted_properties)).unwrap();
    write!(s, "  Explanation: {}\n", response.explanation).unwrap();
    s
}

pub fn format_event_sequence(seq: &ProposedEventSequence) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Event Translation")).unwrap();
    write!(s, "  Events: {}\n", seq.events.len()).unwrap();
    for (i, ev) in seq.events.iter().enumerate() {
        write!(s, "    {}. {} (source: {})\n", i + 1, ev.event_type, ev.source_intent_id).unwrap();
        if !ev.payload.is_empty() {
            write!(s, "       payload: {}\n", format_btreemap(&ev.payload)).unwrap();
        }
    }
    write!(s, "  Explanation: {}\n", seq.explanation).unwrap();
    s
}

pub fn format_policy_decision(decision: &PolicyDecision) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Policy Decision")).unwrap();
    write!(s, "  Selected: {} ({:?})\n", decision.selected.intent.raw_input, decision.selected.intent.intent_type).unwrap();
    write!(s, "  Score: {:.1}\n", decision.selected.score.final_score()).unwrap();
    write!(s, "  Ranked candidates: {}\n", decision.ranked.len()).unwrap();
    for (i, c) in decision.ranked.iter().enumerate() {
        write!(s, "    {}. {} [{:?}] score={:.1}\n", i + 1, c.intent.raw_input, c.intent.intent_type, c.score.final_score()).unwrap();
    }
    write!(s, "  Explanation: {}\n", decision.explanation).unwrap();
    s
}

pub fn format_policy_result(result: &PolicyEvaluationResult) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Policy Evaluation")).unwrap();
    let approved = result.decisions.iter().filter(|d| d.status == PolicyStatus::Approved).count();
    let rejected = result.decisions.iter().filter(|d| d.status == PolicyStatus::Rejected).count();
    let modified = result.decisions.iter().filter(|d| d.status == PolicyStatus::Modified).count();
    let deferred = result.decisions.iter().filter(|d| d.status == PolicyStatus::Deferred).count();
    write!(s, "  Events: {} total, {} approved, {} rejected, {} modified, {} deferred\n",
        result.decisions.len(), approved, rejected, modified, deferred).unwrap();
    for d in &result.decisions {
        write!(s, "    {}: {:?} ({})\n", d.event_id, d.status, d.reason).unwrap();
    }
    write!(s, "  Explanation: {}\n", result.explanation).unwrap();
    s
}

pub fn format_execution(result: &ExecutionPlanResult) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Execution Results")).unwrap();
    let success = result.results.iter().filter(|r| r.success).count();
    let failed = result.results.iter().filter(|r| !r.success).count();
    write!(s, "  Commands: {} total, {} succeeded, {} failed\n", result.results.len(), success, failed).unwrap();
    for r in &result.results {
        let status = if r.success { "OK" } else { "FAIL" };
        write!(s, "    {}: [{}] {}\n", r.command_id, status, r.kernel_result).unwrap();
        if let Some(err) = &r.error {
            write!(s, "      error: {}\n", err).unwrap();
        }
    }
    write!(s, "  Explanation: {}\n", result.explanation).unwrap();
    s
}

pub fn format_trace(trace: &TraceRecord) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Trace Record")).unwrap();
    write!(s, "  Trace ID:    {}\n", trace.trace_id).unwrap();
    write!(s, "  Raw Input:   {}\n", trace.raw_input).unwrap();
    write!(s, "  Intent:      {:?}\n", trace.semantic_response.intent.intent_type).unwrap();
    write!(s, "  Explanation: {}\n", trace.semantic_response.explanation).unwrap();
    write!(s, "  Events:      {}\n", trace.proposed_sequence.events.len()).unwrap();
    write!(s, "  Commands:    {}\n", trace.execution_plan.commands.len()).unwrap();
    let ok = trace.execution_result.results.iter().filter(|r| r.success).count();
    let fail = trace.execution_result.results.iter().filter(|r| !r.success).count();
    write!(s, "  Results:     {} ok, {} failed\n", ok, fail).unwrap();
    s
}

pub fn format_coherence(report: &CoherenceReport) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Coherence Report")).unwrap();
    if report.is_valid {
        write!(s, "  Status: VALID\n").unwrap();
    } else {
        write!(s, "  Status: INVALID ({} violations)\n", report.violations.len()).unwrap();
    }
    write!(s, "  Score:  {:.2}\n", report.score.value()).unwrap();
    for v in &report.violations {
        write!(s, "  Violation: [{}] {} (stage: {})\n", v.code, v.message, v.stage).unwrap();
    }
    s
}

pub fn format_memory(snapshot: &MemorySnapshot) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Memory Snapshot")).unwrap();
    write!(s, "  Update Counter: {}\n", snapshot.state.update_counter).unwrap();
    write!(s, "  Last Trace ID:  {}\n", snapshot.state.last_updated_trace_id).unwrap();
    write!(s, "  Success rates:\n").unwrap();
    for (intent, rate) in &snapshot.success_rate_per_intent {
        write!(s, "    {:?}: {:.0}%\n", intent, rate * 100.0).unwrap();
    }
    write!(s, "  Failure rates:\n").unwrap();
    for (intent, rate) in &snapshot.failure_rate_per_intent {
        write!(s, "    {:?}: {:.0}%\n", intent, rate * 100.0).unwrap();
    }
    s
}

pub fn format_goal_evaluations(evaluations: &[GoalEvaluation]) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Goal Evaluations")).unwrap();
    for eval in evaluations {
        write!(s, "  {}: {:?} → {:?} ({})\n",
            eval.goal_id.0, eval.previous_status, eval.new_status, eval.explanation).unwrap();
    }
    s
}

pub fn format_goal_state(state: &GoalState) -> String {
    let mut s = String::new();
    write!(s, "{}\n", divider("Goal State")).unwrap();
    if state.goals.is_empty() {
        write!(s, "  (no goals registered)\n").unwrap();
    } else {
        for (id, goal) in &state.goals {
            write!(s, "  {}: {:?} — {}\n", id.0, goal.status, goal.description).unwrap();
        }
    }
    s
}

pub fn format_session_state(session_id: &str, trace_count: usize, history_count: usize) -> String {
    format!("[session: {} | {} traces | {} commands]", session_id, trace_count, history_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::runtime::engine::PlatformRuntime;
    use crate::platform::runtime::types::KernelCall;
    use crate::platform::observability::{ExecutionSnapshot, SystemSnapshot, TraceSnapshot};

    fn make_exec_snapshot() -> ExecutionSnapshot {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        ExecutionSnapshot::from_output(&result.output)
    }

    fn make_system_snapshot() -> SystemSnapshot {
        let runtime = PlatformRuntime::new();
        let engine = crate::platform::observability::SnapshotEngine::new();
        let sessions = crate::platform::session::manager::SessionManager::new();
        engine.generate_system_snapshot(&runtime, &sessions, None)
    }

    // ── Formatter purity: formatters are snapshot → String ──────────

    #[test]
    fn test_formatter_does_not_mutate_snapshot() {
        // Rust's & reference guarantees the input is not mutated.
        let snap = make_exec_snapshot();
        let before = serde_json::to_string(&snap).unwrap();
        let _output = format_run_output(&snap, OutputVerbosity::Normal);
        let after = serde_json::to_string(&snap).unwrap();
        assert_eq!(before, after, "formatter mutated the snapshot!");
    }

    #[test]
    fn test_formatter_deterministic_for_identical_snapshots() {
        let snap = make_exec_snapshot();
        let a = format_run_output(&snap, OutputVerbosity::Normal);
        let b = format_run_output(&snap, OutputVerbosity::Normal);
        assert_eq!(a, b, "formatter is not deterministic");
    }

    #[test]
    fn test_formatter_consumes_only_snapshot_types() {
        // All public formatters take snapshot types, not kernel types:
        // - format_run_output(&ExecutionSnapshot, ...)
        // - format_inspect_trace(&TraceSnapshot)
        // - format_system_status(&SystemSnapshot, ...)
        // - format_replay_output(&ExecutionSnapshot, ...)
        // - format_trace_list(..., &[TraceSnapshot])
        let exec = make_exec_snapshot();
        let _ = format_run_output(&exec, OutputVerbosity::Minimal);
        let _ = format_run_output(&exec, OutputVerbosity::Normal);
        let _ = format_run_output(&exec, OutputVerbosity::Verbose);

        let sys = make_system_snapshot();
        let _ = format_system_status(&sys, OutputVerbosity::Normal);

        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let trace_snap = TraceSnapshot::from_trace(trace);
        let _ = format_inspect_trace(&trace_snap);
        let _ = format_replay_output(&exec, true);
        let _ = format_trace_list(Some("s1"), &[trace_snap]);
    }

    // ── System Status formatter ─────────────────────────────────────

    #[test]
    fn test_format_system_status_is_deterministic() {
        let sys = make_system_snapshot();
        let a = format_system_status(&sys, OutputVerbosity::Normal);
        let b = format_system_status(&sys, OutputVerbosity::Normal);
        assert_eq!(a, b);
    }

    #[test]
    fn test_format_system_status_different_verbosity() {
        let sys = make_system_snapshot();
        let minimal = format_system_status(&sys, OutputVerbosity::Minimal);
        let normal = format_system_status(&sys, OutputVerbosity::Normal);
        // Normal should have more content than minimal
        assert!(normal.len() >= minimal.len());
    }

    // ── Inspect trace formatter ─────────────────────────────────────

    #[test]
    fn test_format_inspect_trace_is_deterministic() {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let snap = TraceSnapshot::from_trace(trace);
        let a = format_inspect_trace(&snap);
        let b = format_inspect_trace(&snap);
        assert_eq!(a, b);
    }

    // ── Replay formatter ────────────────────────────────────────────

    #[test]
    fn test_format_replay_output_is_deterministic() {
        let snap = make_exec_snapshot();
        let a = format_replay_output(&snap, true);
        let b = format_replay_output(&snap, true);
        assert_eq!(a, b);
    }

    #[test]
    fn test_format_replay_output_shows_match_status() {
        let snap = make_exec_snapshot();
        let confirmed = format_replay_output(&snap, true);
        let mismatch = format_replay_output(&snap, false);
        assert!(confirmed.contains("CONFIRMED"));
        assert!(mismatch.contains("MISMATCH"));
    }

    // ── Trace list formatter ────────────────────────────────────────

    #[test]
    fn test_format_trace_list_empty() {
        let output = format_trace_list(None, &[]);
        assert!(output.contains("No traces"));
    }

    #[test]
    fn test_format_trace_list_with_session() {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let trace_snap = TraceSnapshot::from_trace(trace);
        let output = format_trace_list(Some("s1"), &[trace_snap]);
        assert!(output.contains("s1"));
        assert!(output.contains("find nodes"));
    }

    #[test]
    fn test_format_trace_list_no_session() {
        let mut runtime = PlatformRuntime::new();
        let result = runtime.run(KernelCall::new("find nodes"));
        let trace = runtime.get_trace(&result.trace_id).unwrap();
        let trace_snap = TraceSnapshot::from_trace(trace);
        let output = format_trace_list(None, &[trace_snap]);
        assert!(output.contains("Runtime traces"));
        assert!(output.contains("find nodes"));
    }
}
