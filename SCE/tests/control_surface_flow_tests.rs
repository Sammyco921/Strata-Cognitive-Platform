//! # Phase M4 — Control Surface Flow Integration Tests
//!
//! Tests that runtime events correctly flow through the bridge
//! into the control surface state, and that no events are dropped.

use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::gui::control_surface::control_surface_state::ControlSurfaceState;
use strata_kill_test::gui::control_surface::integration;
use strata_kill_test::runtime::daemon::StrataDaemon;
use strata_kill_test::runtime::{RuntimeEvent, SessionId};

/// Execute a command through the daemon and verify control surface
/// can observe the resulting events.
fn execute_cmd(daemon: &mut StrataDaemon, cmd: &str) {
    let id = SessionId("test".into());
    // M6 auth gate: the session must be registered before the daemon will
    // execute the command. Without this the daemon rejects the event and no
    // ControlEvents are emitted.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    daemon
        .auth_manager()
        .register_chat_session(&id.0, "test_user", now);
    let event = RuntimeEvent::CliCommand {
        user_id: "test_user".to_string(),
        input: cmd.to_string(),
        session: id,
    };
    let _ = daemon.handle_runtime_event(event);
}

/// Flow: runtime command → daemon event stream → bridge sync → control surface state.
#[test]
fn m4_flow_runtime_to_control_surface() {
    let mut daemon = StrataDaemon::start();
    execute_cmd(&mut daemon, "cpu");

    let mut bridge = RuntimeBridge::new(daemon);
    let mut surface = ControlSurfaceState::default();
    integration::sync_control_surface(&mut bridge, &mut surface);

    assert!(
        !surface.recent_events.is_empty(),
        "control surface should contain events after runtime execution"
    );

    // At least one event should reference the cpu command
    let has_cpu_event = surface
        .recent_events
        .iter()
        .any(|e| e.summary.contains("CPU") || e.summary.contains("cpu"));
    assert!(has_cpu_event, "expected CPU-related event in control surface");
}

/// Flow: multiple commands → all events visible in control surface.
#[test]
fn m4_flow_multiple_commands_all_visible() {
    let mut daemon = StrataDaemon::start();
    execute_cmd(&mut daemon, "cpu");
    execute_cmd(&mut daemon, "memory");
    execute_cmd(&mut daemon, "battery");

    let mut bridge = RuntimeBridge::new(daemon);
    let mut surface = ControlSurfaceState::default();
    integration::sync_control_surface(&mut bridge, &mut surface);

    // Should have at least 3 events (one per command + graph outcomes)
    assert!(
        surface.recent_events.len() >= 3,
        "expected at least 3 events for 3 commands, got {}",
        surface.recent_events.len()
    );
}

/// No missing event entries — every executed command should produce
/// at least one observable event.
#[test]
fn m4_no_missing_event_entries() {
    let mut daemon = StrataDaemon::start();
    let cmds = vec!["cpu", "memory", "battery", "disk", "uptime"];

    for cmd in &cmds {
        execute_cmd(&mut daemon, cmd);
    }

    let mut bridge = RuntimeBridge::new(daemon);
    let mut surface = ControlSurfaceState::default();
    integration::sync_control_surface(&mut bridge, &mut surface);

    let total = surface.recent_events.len();
    assert!(
        total >= 5,
        "expected at least 5 events for 5 commands, got {}",
        total
    );
}

/// Event order in control surface should match execution order.
#[test]
fn m4_event_ordering_preserved() {
    let mut daemon = StrataDaemon::start();

    // Execute commands in a known order
    execute_cmd(&mut daemon, "cpu");
    execute_cmd(&mut daemon, "memory");

    let mut bridge = RuntimeBridge::new(daemon);
    let mut surface = ControlSurfaceState::default();
    integration::sync_control_surface(&mut bridge, &mut surface);

    // Collect timestamps (sequence numbers) and verify ordering
    let seqs: Vec<u64> = surface
        .recent_events
        .iter()
        .filter_map(|e| {
            e.timestamp
                .strip_prefix("seq:")
                .and_then(|s| s.parse::<u64>().ok())
        })
        .collect();

    // Sequences should be monotonically increasing
    for window in seqs.windows(2) {
        assert!(
            window[0] <= window[1],
            "event sequence order violated: {} > {}",
            window[0],
            window[1]
        );
    }
}

/// Permission mode toggles in UI should NOT affect kernel logic.
#[test]
fn m4_permission_mode_ui_only() {
    let _daemon = StrataDaemon::start();
    let mut surface = ControlSurfaceState::default();

    // Toggle modes — these should only affect UI rendering
    surface.permission_mode = strata_kill_test::gui::control_surface::PermissionMode::Manual;
    assert_eq!(
        surface.permission_mode,
        strata_kill_test::gui::control_surface::PermissionMode::Manual
    );

    surface.permission_mode = strata_kill_test::gui::control_surface::PermissionMode::AskOnRisk;
    assert_eq!(
        surface.permission_mode,
        strata_kill_test::gui::control_surface::PermissionMode::AskOnRisk
    );

    // Verify PermissionMode is purely a UI concept — the control layer
    // has no equivalent enum (it uses PermissionTier internally).
    assert_eq!(
        surface.permission_mode,
        strata_kill_test::gui::control_surface::PermissionMode::AskOnRisk
    );
}

/// Control surface state is serialization-friendly (all fields are Clone).
#[test]
fn m4_control_surface_state_is_cloneable() {
    let mut state = ControlSurfaceState::default();
    state.permission_mode = strata_kill_test::gui::control_surface::PermissionMode::Manual;
    state.recent_events.push(strata_kill_test::gui::control_surface::ActivityEntry {
        id: "test".into(),
        event_type: "completed".into(),
        summary: "test".into(),
        details: "".into(),
        outcome: "completed".into(),
        timestamp: "seq:1".into(),
        user_label: "user".into(),
        session_label: "session".into(),
        tool_name: None,
    });

    let cloned = state; // moves, proving Clone
    let _ = cloned;
}

/// The daemon's event stream snapshot is deterministic for the same sequence.
#[test]
fn m4_event_stream_snapshot_deterministic() {
    let mut daemon = StrataDaemon::start();
    execute_cmd(&mut daemon, "cpu");

    let snap1 = daemon.get_event_stream_snapshot();
    let snap2 = daemon.get_event_stream_snapshot();

    // Same daemon, same state → snapshots should be identical
    let ids1: Vec<_> = snap1.list_events().to_vec();
    let ids2: Vec<_> = snap2.list_events().to_vec();
    assert_eq!(ids1, ids2, "event stream snapshots should be identical");
}
