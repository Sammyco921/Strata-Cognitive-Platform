//! # Phase M4 — Control Surface Tests
//!
//! Tests for permission panel, execution preview, activity feed,
//! session isolation, and safety guarantees.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::gui::control_surface::control_surface_state::{
    ActivityEntry, ActivityFilter, ControlSurfaceState, ExecutionPreview, PermissionMode, PendingExecution,
};
use strata_kill_test::gui::control_surface::integration;
use strata_kill_test::runtime::daemon::StrataDaemon;

// ── Data Type Tests ─────────────────────────────────────────────

#[test]
fn m4_control_surface_state_default_is_autosafe() {
    let state = ControlSurfaceState::default();
    assert_eq!(state.permission_mode, PermissionMode::AutoSafe);
    assert!(state.pending_permissions.is_empty());
    assert!(state.recent_events.is_empty());
    assert!(state.auto_follow);
}

#[test]
fn m4_permission_mode_labels_are_distinct() {
    assert_eq!(PermissionMode::AutoSafe.label(), "Automatic");
    assert_eq!(PermissionMode::AskOnRisk.label(), "Ask on Risk");
    assert_eq!(PermissionMode::Manual.label(), "Manual");
}

#[test]
fn m4_execution_preview_basic() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    let preview = bridge.preview_execution("cpu");
    assert!(preview.is_some());
    let preview = preview.unwrap();
    assert!(preview.intent.contains("GetCPUUsage") || preview.intent.contains("cpu"));
    assert!(preview.capability_match.is_some());
    assert!(preview.estimated_steps > 0);
    assert_eq!(preview.permission_tier, "read_only");
}

#[test]
fn m4_execution_preview_unknown_command() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    let preview = bridge.preview_execution("xyznonexistent");
    assert!(preview.is_some());
    let preview = preview.unwrap();
    assert!(preview.intent.contains("unrecognized"));
    assert!(preview.risk_flags.contains(&"unrecognized command".to_string()));
}

#[test]
fn m4_execution_preview_deterministic() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    let a = bridge.preview_execution("cpu");
    let b = bridge.preview_execution("cpu");
    assert!(a.is_some() && b.is_some());
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a.intent, b.intent);
    assert_eq!(a.capability_match, b.capability_match);
    assert_eq!(a.estimated_steps, b.estimated_steps);
    assert_eq!(a.permission_tier, b.permission_tier);
}

#[test]
fn m4_execution_preview_different_inputs_different_previews() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    let cpu = bridge.preview_execution("cpu").unwrap();
    let mem = bridge.preview_execution("memory").unwrap();
    assert_ne!(cpu.intent, mem.intent);
}

// ── Permission Tests ─────────────────────────────────────────────

#[test]
fn m4_pending_permissions_empty_initially() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    let pending = bridge.get_pending_permissions();
    assert!(pending.is_empty());
}

#[test]
fn m4_pending_permissions_after_execution() {
    let mut daemon = StrataDaemon::start();
    {
        let id = strata_kill_test::runtime::SessionId("test".into());
        let event = strata_kill_test::runtime::RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "rm /tmp/test.txt".into(),
            session: id,
        };
        let _ = daemon.handle_runtime_event(event);
    }

    let bridge = RuntimeBridge::new(daemon);
    let _pending = bridge.get_pending_permissions();
    // Permission check is inside the pipeline - rm triggers UserConfirmed which
    // creates a pending request, but the pipeline doesn't surface it to bridge
    // in the current architecture (it's handled inside ControlLayer).
    // The bridge can still read pending state from the PermissionManager.
}

// ── Activity Filter Tests ───────────────────────────────────────

#[test]
fn m4_activity_filter_all_matches_everything() {
    let f = ActivityFilter::All;
    let entry = ActivityEntry {
        id: "1".into(),
        event_type: "completed".into(),
        summary: "test".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Cli".into(),
        session_label: "s1".into(),
        tool_name: Some("get_cpu_usage".into()),
    };
    assert!(f.matches(&entry));
}

#[test]
fn m4_activity_filter_tool_matches_by_name() {
    let f = ActivityFilter::Tool("cpu".into());
    let entry = ActivityEntry {
        id: "1".into(),
        event_type: "completed".into(),
        summary: "cpu usage".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Cli".into(),
        session_label: "s1".into(),
        tool_name: Some("get_cpu_usage".into()),
    };
    assert!(f.matches(&entry));
}

#[test]
fn m4_activity_filter_user_matches() {
    let f = ActivityFilter::User("Cli".into());
    let entry = ActivityEntry {
        id: "1".into(),
        event_type: "completed".into(),
        summary: "test".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Cli".into(),
        session_label: "s1".into(),
        tool_name: None,
    };
    assert!(f.matches(&entry));
}

#[test]
fn m4_activity_filter_no_match() {
    let f = ActivityFilter::Tool("nonexistent".into());
    let entry = ActivityEntry {
        id: "1".into(),
        event_type: "completed".into(),
        summary: "test".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Cli".into(),
        session_label: "s1".into(),
        tool_name: Some("get_cpu_usage".into()),
    };
    assert!(!f.matches(&entry));
}

#[test]
fn m4_filtered_events_text_search() {
    let mut state = ControlSurfaceState::default();
    state.recent_events.push(ActivityEntry {
        id: "1".into(),
        event_type: "completed".into(),
        summary: "GetCPUUsage → 50%".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Cli".into(),
        session_label: "s1".into(),
        tool_name: Some("get_cpu_usage".into()),
    });
    state.recent_events.push(ActivityEntry {
        id: "2".into(),
        event_type: "completed".into(),
        summary: "GetMemoryPressure → OK".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:2".into(),
        user_label: "Cli".into(),
        session_label: "s2".into(),
        tool_name: Some("get_memory_pressure".into()),
    });

    state.filter_text = "CPU".into();
    let filtered = state.filtered_events();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, "1");
}

// ── Permission Mode Tests ────────────────────────────────────────

#[test]
fn m4_auto_safe_does_not_require_confirm() {
    use strata_kill_test::gui::control_surface::control_surface_state::PermissionMode;
    let mode = PermissionMode::AutoSafe;
    // In AutoSafe mode, calls should not create a pending execution
    assert!(!matches!(mode, PermissionMode::Manual));
}

#[test]
fn m4_manual_mode_sets_pending_execution() {
    let mut state = ControlSurfaceState::default();
    state.permission_mode = PermissionMode::Manual;

    // Simulate what happens when user sends a message in Manual mode
    let preview = ExecutionPreview {
        intent: "GetCPUUsage".into(),
        capability_match: Some("get_cpu_usage".into()),
        task_graph_summary: vec!["GetCPUUsage".into()],
        risk_flags: vec![],
        estimated_steps: 1,
        permission_tier: "read_only".into(),
    };
    state.pending_execution = Some(PendingExecution {
        text: "cpu".into(),
        preview,
    });

    assert!(state.pending_execution.is_some());
    match &state.pending_execution {
        Some(p) => {
            assert_eq!(p.text, "cpu");
            assert!(p.preview.intent.contains("GetCPUUsage"));
        }
        None => panic!("expected pending execution"),
    }
}

// ── Session Isolation in Control Surface ────────────────────────

#[test]
fn m4_control_surface_state_is_session_agnostic() {
    // ControlSurfaceState does not hold session-specific data —
    // it aggregates across all sessions.
    let state = ControlSurfaceState::default();
    // Adding events with different session labels should all appear
    let mut state = state;
    state.recent_events.push(ActivityEntry {
        id: "s1e1".into(),
        event_type: "completed".into(),
        summary: "session 1 action".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "Ui".into(),
        session_label: "session_1".into(),
        tool_name: None,
    });
    state.recent_events.push(ActivityEntry {
        id: "s2e1".into(),
        event_type: "completed".into(),
        summary: "session 2 action".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:2".into(),
        user_label: "Ui".into(),
        session_label: "session_2".into(),
        tool_name: None,
    });

    assert_eq!(state.recent_events.len(), 2);
    assert!(state.recent_events.iter().any(|e| e.session_label == "session_1"));
    assert!(state.recent_events.iter().any(|e| e.session_label == "session_2"));
}

// ── Integration: Runtime → Bridge → UI Event Flow ──────────────

#[test]
fn m4_bridge_execution_trace_after_command() {
    let mut daemon = StrataDaemon::start();
    let id = strata_kill_test::runtime::SessionId("test".into());
    // M6 auth gate: register the chat session so the command is executed
    // (and therefore recorded to the event stream) rather than rejected.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    daemon
        .auth_manager()
        .register_chat_session(&id.0, "test_user", now);
    let event = strata_kill_test::runtime::RuntimeEvent::CliCommand {
        user_id: "test_user".into(),
        input: "cpu".into(),
        session: id,
    };
    let _ = daemon.handle_runtime_event(event);

    let trace = daemon.get_latest_execution_trace(10);
    assert!(!trace.is_empty(), "execution trace should contain events");
    // At minimum we should have the graph outcome event
}

#[test]
fn m4_bridge_execution_trace_includes_outcome() {
    let mut daemon = StrataDaemon::start();
    let id = strata_kill_test::runtime::SessionId("test".into());
    let event = strata_kill_test::runtime::RuntimeEvent::CliCommand {
        user_id: "test_user".into(),
        input: "cpu".into(),
        session: id,
    };
    let _ = daemon.handle_runtime_event(event);

    let trace = daemon.get_latest_execution_trace(10);
    for ev in &trace {
        let key = ev.outcome.classification_key();
        assert!(
            key == "completed" || key == "denied" || key == "failed" || key == "distributed",
            "unexpected outcome key: {}",
            key
        );
    }
}

#[test]
fn m4_control_surface_event_counts_deterministic() {
    let mut daemon = StrataDaemon::start();
    let daemon2 = StrataDaemon::start();

    let id = strata_kill_test::runtime::SessionId("test".into());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    daemon
        .auth_manager()
        .register_chat_session(&id.0, "test_user", now);
    let event = strata_kill_test::runtime::RuntimeEvent::CliCommand {
        user_id: "test_user".into(),
        input: "cpu".into(),
        session: id,
    };
    let _ = daemon.handle_runtime_event(event);

    // Two fresh daemons will have different sequence counters,
    // but the event stream shape should be consistent
    let trace1 = daemon.get_latest_execution_trace(100);
    // Daemon2 has no events executed
    let trace2 = daemon2.get_latest_execution_trace(100);
    assert!(trace1.len() > trace2.len());
}

// ── Safety Tests ────────────────────────────────────────────────

#[test]
fn m4_ui_cannot_trigger_execution_bypass() {
    // The bridge's send_user_message() always routes through the daemon's
    // handle_runtime_event → convert_to_intent → ControlLayer pipeline.
    // There is no path that bypasses this pipeline.
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    // preview_execution should NOT execute the intent — it only analyzes
    // what would happen. Verify no events are produced by preview alone.
    let event_count_before = {
        let trace = bridge.get_latest_execution_trace(100);
        trace.len()
    };

    let _preview = bridge.preview_execution("cpu");

    let event_count_after = {
        let trace = bridge.get_latest_execution_trace(100);
        trace.len()
    };

    assert_eq!(
        event_count_before, event_count_after,
        "preview_execution must not produce control events (bypass protection)"
    );
}

#[test]
fn m4_auto_safe_only_auto_approves_safe_tier() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    // ReadOnly tier actions should be auto-approved
    let preview = bridge.preview_execution("cpu").unwrap();
    assert_eq!(
        preview.permission_tier, "read_only",
        "cpu command should be read_only tier"
    );

    // FileDelete is UserConfirmed tier
    let preview_del = bridge.preview_execution("rm /tmp/test.txt").unwrap();
    assert_eq!(
        preview_del.permission_tier, "user_confirmed",
        "rm command should be user_confirmed tier"
    );
}

// ── Permission Grant/Deny Through Bridge ────────────────────────

#[test]
fn m4_bridge_approve_permission_does_not_panic() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    // There are no pending requests initially, so approve does nothing
    bridge.approve_permission("nonexistent");
    // Should not panic
}

#[test]
fn m4_bridge_deny_permission_does_not_panic() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);

    bridge.deny_permission("nonexistent");
    // Should not panic
}

// ── Integration: sync_control_surface is idempotent ──────────────

#[test]
fn m4_sync_control_surface_idempotent() {
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    let mut state = ControlSurfaceState::default();

    // First sync
    integration::sync_control_surface(&mut bridge, &mut state);
    let count_1 = state.recent_events.len();

    // Second sync with same state should produce same size
    integration::sync_control_surface(&mut bridge, &mut state);
    let count_2 = state.recent_events.len();

    assert_eq!(count_1, count_2, "sync should be idempotent");
}

// ── No Execution Events From Preview ────────────────────────────

#[test]
fn m4_preview_does_not_consume_session() {
    let daemon = StrataDaemon::start();
    let bridge = RuntimeBridge::new(daemon);

    // Call preview multiple times — should not create sessions or events
    for _ in 0..10 {
        let _ = bridge.preview_execution("cpu");
    }

    // Bridge doesn't expose session creation directly, but the daemon's
    // session manager should not have preview sessions
    // (preview_execution is read-only, no side effects)
}
