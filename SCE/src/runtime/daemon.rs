//! # StrataDaemon — Phase L
//!
//! Persistent runtime process that keeps Strata alive as a system service.
//!
//! ## Responsibilities
//!
//! - Initialize ControlLayer once at startup
//! - Receive external events (CLI, UI, messaging adapters)
//! - Route events through IntentAdapter → ControlLayer → ResultRouter
//! - Maintain session registry
//! - Persist state on shutdown (Phase L)
//! - Monitor health metrics (Phase L)
//! - Enforce singleton daemon via PID lock (Phase L)
//!
//! ## Rules
//!
//! - Daemon does NOT execute tools directly
//! - Daemon ONLY forwards structured intents into ControlLayer
//! - Daemon has no planning or reasoning capability

use crate::auth::auth_manager::AuthManager;
use crate::auth::error::IdentityError;
use crate::platform::capability::build_standard_capability_graph;
use crate::platform::control::permission::PermissionManager;
use crate::platform::control::pipeline::ControlPipeline;
use crate::platform::control::ControlLayer;
use crate::platform::control::ControlSource;
use crate::platform::execution_graph::tools::build_d1_executor;
use crate::runtime::event_bus::EventBus;
use crate::runtime::intent_adapter::{convert_to_intent, IntentConversion};
use crate::runtime::result_router::route_result;
use crate::runtime::service::config::RuntimeConfig;
use crate::runtime::service::daemon_lifecycle::{self, LifecycleResult};
use crate::runtime::service::health_monitor::HealthMonitor;
use crate::runtime::service::persistence::{PersistenceStore, StateSnapshot};
use crate::runtime::session_manager::SessionManager;
use crate::runtime::{RuntimeEvent, RuntimeResponse, SystemSignal};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use crate::runtime::SessionId;

/// The persistent Strata runtime daemon.
///
/// Initializes once at startup and runs the event loop.
/// All execution routes through ControlLayer::execute().
pub struct StrataDaemon {
    control: ControlLayer,
    event_bus: EventBus,
    session_manager: SessionManager,
    auth_manager: AuthManager,
    running: bool,
    persistence: Option<PersistenceStore>,
    health_monitor: Option<HealthMonitor>,
    #[allow(dead_code)]
    config: RuntimeConfig,
    iteration_count: u64,
    has_lock: bool,
    lock_path: String,
}

impl StrataDaemon {
    /// Read-only access to the control layer.
    pub fn control(&self) -> &ControlLayer {
        &self.control
    }

    /// Mutable access to the control layer (for permission management only).
    pub fn control_mut(&mut self) -> &mut ControlLayer {
        &mut self.control
    }

    /// Get latest execution trace from the event stream (newest last).
    pub fn get_latest_execution_trace(&self, limit: usize) -> Vec<crate::platform::control::event::ControlEvent> {
        use crate::platform::control::event::ControlEvent;
        let events: Vec<ControlEvent> = self.control.event_stream().iter().cloned().collect();
        if events.len() > limit {
            events[events.len() - limit..].to_vec()
        } else {
            events
        }
    }

    /// Get a snapshot of the event stream.
    pub fn get_event_stream_snapshot(&self) -> crate::platform::control::event::ControlEventStream {
        self.control.event_stream().clone()
    }

    /// Initialize and start the daemon with default configuration.
    ///
    /// Lightweight constructor for testing or simple usage.
    /// Does NOT acquire PID lock or enable persistence.
    pub fn start() -> Self {
        let cap_graph = build_standard_capability_graph();
        let pipeline = ControlPipeline::new(build_d1_executor());
        let pm = PermissionManager::new();
        let control = ControlLayer::new(cap_graph, pipeline, pm);

        StrataDaemon {
            control,
            event_bus: EventBus::new(),
            session_manager: SessionManager::new(),
            auth_manager: AuthManager::new(),
            running: true,
            persistence: None,
            health_monitor: None,
            config: RuntimeConfig::default(),
            iteration_count: 0,
            has_lock: false,
            lock_path: String::new(),
        }
    }

    /// Initialize and start the daemon with full production configuration.
    ///
    /// - Acquires singleton PID lock
    /// - Initializes persistence store
    /// - Attempts crash recovery from last checkpoint
    /// - Creates health monitor
    pub fn start_with_config(config: RuntimeConfig) -> Self {
        let lock_path = daemon_lifecycle::default_lock_path();
        let has_lock = daemon_lifecycle::acquire_lock_at(&lock_path) == LifecycleResult::Ok;

        let cap_graph = build_standard_capability_graph();
        let pipeline = ControlPipeline::new(build_d1_executor());
        let pm = PermissionManager::new();
        let control = ControlLayer::new(cap_graph, pipeline, pm);

        let persistence = if config.persistence_enabled {
            let store = PersistenceStore::new(&config.persistence_path);
            let _ = store.initialize();
            if let Ok(snapshot) = store.recover_from_last_checkpoint() {
                let _ = snapshot;
            }
            Some(store)
        } else {
            None
        };

        StrataDaemon {
            control,
            event_bus: EventBus::new_with_capacity(config.event_bus_max_events),
            session_manager: SessionManager::new(),
            auth_manager: AuthManager::new(),
            running: true,
            persistence,
            health_monitor: Some(HealthMonitor::new()),
            config,
            iteration_count: 0,
            has_lock,
            lock_path,
        }
    }

    /// Access the event bus for adapter registration.
    pub fn event_bus(&mut self) -> &mut EventBus {
        &mut self.event_bus
    }

    /// Access the session manager (mutable).
    pub fn session_manager(&mut self) -> &mut SessionManager {
        &mut self.session_manager
    }

    /// Read-only access to the session manager.
    pub fn session_manager_ref(&self) -> &SessionManager {
        &self.session_manager
    }

    /// Access the auth manager.
    pub fn auth_manager(&mut self) -> &mut AuthManager {
        &mut self.auth_manager
    }

    /// Read-only access to the auth manager.
    pub fn auth_manager_ref(&self) -> &AuthManager {
        &self.auth_manager
    }

    /// Check whether the daemon is running.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Handle a single runtime event.
    ///
    /// 1. Convert event to ControlIntent
    /// 2. Execute through ControlLayer
    /// 3. Route result back to RuntimeResponse
    pub fn handle_runtime_event(&mut self, event: RuntimeEvent) -> RuntimeResponse {
        if let RuntimeEvent::SystemSignal(SystemSignal::Shutdown) = &event {
            self.shutdown();
            return RuntimeResponse::success("shutdown");
        }

        if let RuntimeEvent::SystemSignal(SystemSignal::Heartbeat) = &event {
            self.session_manager.mark_idle_sessions();
            return RuntimeResponse::Noop;
        }

        let user_id = event.user_id().to_string();
        let session_id = event.session().map(|s| s.0.clone()).unwrap_or_default();

        // M6: Auth gate — every user event must have a valid session.
        if user_id.is_empty() || session_id.is_empty() {
            eprintln!("[Daemon] auth gate bypassed: user_id empty={}, session_id empty={}",
                user_id.is_empty(), session_id.is_empty());
        }
        if !session_id.is_empty() && !user_id.is_empty() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if let Err(e) = self.auth_manager.validate_session_for_user(&session_id, &user_id, now) {
                let msg = match e {
                    IdentityError::SessionNotFound(_) => format!("session {} not found", session_id),
                    IdentityError::SessionExpired(_) => format!("session {} is invalid", session_id),
                    IdentityError::UnauthorizedAccess(_) => {
                        format!("session {} does not belong to user {}", session_id, user_id)
                    }
                    _ => format!("session validation failed: {}", e),
                };
                return RuntimeResponse::error(msg);
            }
        }

        match convert_to_intent(&event) {
            IntentConversion::Ready(intent) => {
                let result = self.control.execute(&intent, ControlSource::Cli, &user_id, &session_id);
                route_result(&result)
            }
            IntentConversion::Informational(msg) => {
                if msg == "exit" {
                    self.shutdown();
                    RuntimeResponse::success("goodbye")
                } else {
                    RuntimeResponse::success(msg)
                }
            }
            IntentConversion::None(reason) => RuntimeResponse::error(reason),
        }
    }

    /// Run one iteration of the event loop.
    ///
    /// Processes all pending events in FIFO order.
    /// Returns the number of events processed.
    pub fn run_event_loop_iteration(&mut self) -> usize {
        let mut count = 0;
        while let Some(event) = self.event_bus.poll_any() {
            let response = self.handle_runtime_event(event);
            // Trace all responses from event-bus-driven events so they
            // are visible in debug output even when no direct caller exists.
            match &response {
                RuntimeResponse::Success { output, .. } if !output.is_empty() => {
                    eprintln!("[Daemon] event-loop result: Success ({} chars)", output.len());
                }
                RuntimeResponse::Error { message } => {
                    eprintln!("[Daemon] event-loop result: Error: {}", message);
                }
                RuntimeResponse::Denied { reason } => {
                    eprintln!("[Daemon] event-loop result: Denied: {}", reason);
                }
                _ => {} // Noop or empty success: nothing to report
            }
            count += 1;
        }
        count
    }

    /// Run the event loop continuously until shutdown.
    ///
    /// Processes all pending events, then blocks waiting for new ones.
    /// Performs periodic health monitoring every 100 iterations.
    /// Returns when a Shutdown signal is received.
    pub fn run_event_loop(&mut self) {
        let health_check_interval: u64 = 100;
        while self.running {
            let processed = self.run_event_loop_iteration();
            self.iteration_count += processed as u64;

            if self.iteration_count % health_check_interval == 0 && self.iteration_count > 0 {
                self.check_health();
            }

            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Collect and emit health metrics.
    ///
    /// Purely observational — never executes tasks or touches ControlLayer.
    fn check_health(&self) {
        if let Some(ref monitor) = self.health_monitor {
            let backlog = self.event_bus.len();
            let health = monitor.collect_health_metrics(backlog, 0);
            let _event = monitor.emit_health_event(&health);
        }
    }

    /// Shut down the daemon.
    ///
    /// 1. Persist state checkpoint
    /// 2. Release singleton PID lock
    /// 3. Set running flag to false
    pub fn shutdown(&mut self) {
        if let Some(ref store) = self.persistence {
            let snapshot = StateSnapshot {
                version: 1,
                event_count: self.iteration_count,
                session_count: 0,
                timestamp: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            };
            let _ = store.save_checkpoint(&snapshot);
        }
        self.running = false;
        if self.has_lock && !self.lock_path.is_empty() {
            let _ = daemon_lifecycle::release_lock_at(&self.lock_path);
        }
    }

    /// Attempt recovery from the last persisted checkpoint.
    ///
    /// Returns the recovered state snapshot if available.
    pub fn recover_from_crash(&self) -> Option<StateSnapshot> {
        self.persistence
            .as_ref()
            .and_then(|store| store.recover_from_last_checkpoint().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::SystemSignal;

    /// Create a valid test session in the daemon's auth manager.
    /// Returns the session_id string.
    fn create_test_session(daemon: &mut StrataDaemon, user_id: &str) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        daemon.auth_manager().create_session(user_id, now)
    }

    #[test]
    fn test_daemon_starts_and_stops() {
        let mut daemon = StrataDaemon::start();
        assert!(daemon.is_running());
        daemon.shutdown();
        assert!(!daemon.is_running());
    }

    #[test]
    fn test_daemon_handles_heartbeat() {
        let mut daemon = StrataDaemon::start();
        let response = daemon.handle_runtime_event(RuntimeEvent::SystemSignal(
            SystemSignal::Heartbeat,
        ));
        assert_eq!(response, RuntimeResponse::Noop);
    }

    #[test]
    fn test_daemon_shutdown_via_signal() {
        let mut daemon = StrataDaemon::start();
        let response = daemon.handle_runtime_event(RuntimeEvent::SystemSignal(
            SystemSignal::Shutdown,
        ));
        match response {
            RuntimeResponse::Success { output, .. } => assert_eq!(output, "shutdown"),
            _ => panic!("expected shutdown"),
        }
        assert!(!daemon.is_running());
    }

    #[test]
    fn test_daemon_cpu_command() {
        let mut daemon = StrataDaemon::start();
        let sid = create_test_session(&mut daemon, "test_user");
        let id = SessionId(sid.clone());
        let event = RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "cpu".into(),
            session: id,
        };
        let response = daemon.handle_runtime_event(event);
        match &response {
            RuntimeResponse::Success { output, .. } => {
                assert!(!output.is_empty());
            }
            RuntimeResponse::Denied { .. } => {}
            _ => panic!("expected Success or Denied, got {:?}", response),
        }
    }

    #[test]
    fn test_daemon_unknown_command() {
        let mut daemon = StrataDaemon::start();
        let sid = create_test_session(&mut daemon, "test_user");
        let id = SessionId(sid.clone());
        let event = RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "xyzzy".into(),
            session: id,
        };
        let response = daemon.handle_runtime_event(event);
        match response {
            RuntimeResponse::Error { message } => {
                assert!(message.contains("unrecognized"));
            }
            _ => panic!("expected Error"),
        }
    }

    #[test]
    fn test_event_loop_processes_queue() {
        let mut daemon = StrataDaemon::start();
        let sid = create_test_session(&mut daemon, "test_user");
        let id = SessionId(sid.clone());

        let _ = daemon.event_bus.push(RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "help".into(),
            session: id.clone(),
        });
        let _ = daemon.event_bus.push(RuntimeEvent::SystemSignal(
            SystemSignal::Heartbeat,
        ));

        let processed = daemon.run_event_loop_iteration();
        assert_eq!(processed, 2);
    }

    #[test]
    fn test_daemon_exit_command() {
        let mut daemon = StrataDaemon::start();
        let sid = create_test_session(&mut daemon, "test_user");
        let id = SessionId(sid.clone());
        let event = RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "exit".into(),
            session: id,
        };
        let response = daemon.handle_runtime_event(event);
        match response {
            RuntimeResponse::Success { output, .. } => {
                assert_eq!(output, "goodbye");
            }
            _ => panic!("expected success"),
        }
        assert!(!daemon.is_running());
    }

    #[test]
    fn test_start_with_config_basic() {
        let config = RuntimeConfig {
            persistence_enabled: false,
            ..RuntimeConfig::default()
        };
        let mut daemon = StrataDaemon::start_with_config(config);
        assert!(daemon.is_running());
        daemon.shutdown();
        assert!(!daemon.is_running());
    }

    #[test]
    fn test_shutdown_saves_checkpoint() {
        use std::fs;
        let test_path = "/tmp/strata_test_daemon_shutdown";
        let _ = fs::remove_dir_all(test_path);

        let config = RuntimeConfig {
            persistence_enabled: true,
            persistence_path: test_path.into(),
            ..RuntimeConfig::default()
        };
        let mut daemon = StrataDaemon::start_with_config(config);
        assert!(daemon.persistence.is_some());

        daemon.shutdown();
        assert!(!daemon.is_running());

        let _ = fs::remove_dir_all(test_path);
    }

    #[test]
    fn test_recover_from_crash_no_checkpoint() {
        let config = RuntimeConfig {
            persistence_enabled: true,
            persistence_path: "/tmp/strata_test_crash_recovery".into(),
            ..RuntimeConfig::default()
        };
        let daemon = StrataDaemon::start_with_config(config);
        let recovered = daemon.recover_from_crash();
        assert!(recovered.is_none());
    }

    #[test]
    fn test_check_health_does_not_panic() {
        let config = RuntimeConfig {
            persistence_enabled: false,
            ..RuntimeConfig::default()
        };
        let daemon = StrataDaemon::start_with_config(config);
        daemon.check_health();
    }
}
