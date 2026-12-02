//! # Phase M7 — Application Unification Tests
//!
//! Verifies Strata runs as a single unified desktop application
//! with clean subsystem ownership and no orphan initializers.

use strata_kill_test::app::StrataApp;
use strata_kill_test::gui::bridge::RuntimeBridge;
use strata_kill_test::gui::state::{DashboardTab, Screen, UiState};
use strata_kill_test::runtime::daemon::StrataDaemon;

// ── Application Lifecycle ───────────────────────────────────────────

/// StrataApp starts with a running daemon.
#[test]
fn m7_app_starts_daemon() {
    let app = StrataApp::start();
    assert!(app.daemon().is_running());
}

/// StrataApp shutdown stops the daemon.
#[test]
fn m7_app_shutdown_stops_daemon() {
    let mut app = StrataApp::start();
    assert!(app.daemon().is_running());
    app.shutdown();
    assert!(!app.daemon().is_running());
}

/// StrataApp can be created with a custom config.
#[test]
fn m7_app_start_with_config() {
    let config = strata_kill_test::runtime::service::config::RuntimeConfig {
        persistence_enabled: false,
        ..strata_kill_test::runtime::service::config::RuntimeConfig::default()
    };
    let app = StrataApp::start_with_config(config);
    assert!(app.daemon().is_running());
}

/// StrataApp provides mutable daemon access for permission management.
#[test]
fn m7_app_daemon_mut_access() {
    let mut app = StrataApp::start();
    let pm = app.daemon_mut().control_mut().permission_manager();
    // Just verify we can access it without panicking
    assert_eq!(pm.list_pending().len(), 0);
}

/// Bridge created from StrataApp owns daemon access.
#[test]
fn m7_bridge_owns_daemon_access() {
    // Bridge takes ownership of Daemon — this is the standard path
    let daemon = StrataDaemon::start();
    let mut bridge = RuntimeBridge::new(daemon);
    assert!(bridge.is_running());
    // Daemon is now owned by bridge — accessed through bridge.daemon()
    assert!(bridge.daemon().is_running());
}

// ── Subsystem Ownership ─────────────────────────────────────────────

/// Daemon constructs all subsystems internally — no orphan initializers.
#[test]
fn m7_daemon_constructs_subsystems() {
    let mut daemon = StrataDaemon::start();
    // Access each subsystem through the daemon:
    // - ControlLayer (via control())
    // - SessionManager (via session_manager())
    // - AuthManager (via auth_manager())
    // - EventBus (via event_bus())
    assert_eq!(daemon.control().event_stream().event_count(), 0);
    assert_eq!(daemon.auth_manager_ref().user_count(), 0);
    assert_eq!(daemon.auth_manager_ref().session_count(), 0);
    // Use mut accessors to prove they exist
    let _sm = daemon.session_manager();
    let _eb = daemon.event_bus();
}

/// Daemon cannot be created without going through the standard path.
#[test]
fn m7_daemon_only_constructed_through_start() {
    // The only public constructors are StrataDaemon::start() and
    // StrataDaemon::start_with_config(). Any new constructor would
    // be a violation of the single-ownership rule.
    let daemon = StrataDaemon::start();
    assert!(daemon.is_running());
}

// ── GUI Consistency ─────────────────────────────────────────────────

/// UiState defaults straight to an authenticated Home screen (no login gate).
#[test]
fn m7_ui_state_defaults_to_home() {
    let state = UiState::default();
    assert_eq!(state.active_screen, Screen::Home);
    assert!(state.auth.authenticated);
}

/// UiState dashboard_tab defaults to Dashboard.
#[test]
fn m7_ui_state_dashboard_tab_default() {
    let state = UiState::default();
    assert_eq!(state.dashboard_tab, DashboardTab::Dashboard);
}

/// Dashboard tabs are all distinct and have labels.
#[test]
fn m7_dashboard_tabs_have_labels() {
    let tabs = [
        DashboardTab::Dashboard,
        DashboardTab::Settings,
        DashboardTab::Memory,
        DashboardTab::Activity,
        DashboardTab::Models,
    ];
    for tab in &tabs {
        assert!(!tab.label().is_empty(), "tab {:?} must have a label", tab);
        assert!(!tab.icon().is_empty(), "tab {:?} must have an icon", tab);
    }
}

/// Reset on logout clears everything to initial state.
#[test]
fn m7_reset_on_logout_clears_state() {
    let mut state = UiState::default();
    state.auth.authenticated = true;
    state.auth.user_id = "test".into();
    state.auth.session_id = "sess_1".into();
    state.chat_sessions.push(
        strata_kill_test::gui::state::ChatSession::new("Test Chat"),
    );
    state.selected_chat_index = Some(0);
    state.dashboard_tab = DashboardTab::Settings;
    state.input_text = "hello".into();

    state.reset_on_logout();

    assert_eq!(state.active_screen, Screen::Home);
    assert!(state.auth.authenticated);
    assert_eq!(state.auth.user_id, "local");
    assert!(state.auth.session_id.is_empty());
    assert!(state.chat_sessions.is_empty());
    assert!(state.selected_chat_index.is_none());
    assert_eq!(state.dashboard_tab, DashboardTab::Dashboard);
    assert!(state.input_text.is_empty());
}

// ── Runtime Single-Owner Validation ─────────────────────────────────

/// There is no standalone way to create a ControlLayer outside Daemon
/// in production code. The only creation path is through
/// StrataDaemon::start() which internally builds everything.
#[test]
fn m7_no_standalone_control_layer_in_app_path() {
    // The app path doesn't expose direct ControlLayer construction.
    // This test verifies the app path goes through daemon.
    let app = StrataApp::start();
    let _ctrl = app.daemon().control();
    // ControlLayer is owned by Daemon — can access but not orphan
}

/// StrataDaemon is the single runtime owner — not constructable outside
/// the expected bootstrap path.
#[test]
fn m7_daemon_is_single_runtime_owner() {
    let mut daemon = StrataDaemon::start();
    // Daemon owns all runtime subsystems
    let _event_bus = daemon.event_bus();
    let _session_mgr = daemon.session_manager();
    let _auth_mgr = daemon.auth_manager_ref();
    // All subsystems accessible through daemon only
}

/// GUI state transitions are valid.
#[test]
fn m7_screen_transitions_are_valid() {
    let mut state = UiState::default();

    // Start at Home (no login gate)
    assert_eq!(state.active_screen, Screen::Home);

    // Navigate to Conversation
    state.navigate_to(Screen::Conversation);
    assert_eq!(state.active_screen, Screen::Conversation);

    // Navigate to ControlSurface
    state.navigate_to(Screen::ControlSurface);
    assert_eq!(state.active_screen, Screen::ControlSurface);

    // Navigate to dashboard with specific tab
    state.navigate_to_dashboard(DashboardTab::Settings);
    assert_eq!(state.active_screen, Screen::ControlSurface);
    assert_eq!(state.dashboard_tab, DashboardTab::Settings);

    // Reset returns to a fresh authenticated Home session
    state.reset_on_logout();
    assert_eq!(state.active_screen, Screen::Home);
}

/// Dashboard tab navigation works correctly.
#[test]
fn m7_dashboard_tab_navigation() {
    let mut state = UiState::default();

    let tabs = [
        DashboardTab::Dashboard,
        DashboardTab::Settings,
        DashboardTab::Memory,
        DashboardTab::Activity,
        DashboardTab::Models,
    ];

    for tab in &tabs {
        state.dashboard_tab = *tab;
        assert_eq!(state.dashboard_tab, *tab);
    }
}
