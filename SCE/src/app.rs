//! # StrataApp — M7 Application Unification Layer
//!
//! Single product boundary that owns all subsystems.
//! No subsystem may appear as a standalone "app-like" entity externally.
//!
//! ## Lifecycle
//!
//! STARTUP → AUTH → RUNTIME → GUI → EVENT LOOP → SHUTDOWN
//!
//! ## Ownership Tree
//!
//! StrataApp
//!   ├── Daemon (owns ControlLayer, EventBus, SessionManager, AuthManager)
//!   └── RuntimeBridge (created on GUI launch, borrows Daemon)

use crate::runtime::daemon::StrataDaemon;
use crate::runtime::{RuntimeEvent, SessionId};

/// Unified application root for the Strata desktop product.
///
/// All subsystems are owned under this single root.
/// No standalone initializers, no orphan runtimes.
pub struct StrataApp {
    daemon: StrataDaemon,
}

impl StrataApp {
    /// Bootstrap the full application lifecycle:
    ///
    /// STARTUP → AUTH → RUNTIME → (GUI/CLI)
    ///
    /// Initializes AuthManager, Daemon (with ControlLayer, EventBus,
    /// SessionManager) in a single deterministic sequence.
    /// GUI or CLI mode is launched separately via `run_gui()` or `run_repl()`.
    pub fn start() -> Self {
        StrataApp {
            daemon: StrataDaemon::start(),
        }
    }

    /// Bootstrap the bridge server with persistence enabled.
    pub fn start_bridge() -> Self {
        let config = crate::runtime::service::config::RuntimeConfig::load();
        StrataApp {
            daemon: StrataDaemon::start_with_config(config),
        }
    }

    /// Boot with a production configuration.
    pub fn start_with_config(config: crate::runtime::service::config::RuntimeConfig) -> Self {
        StrataApp {
            daemon: StrataDaemon::start_with_config(config),
        }
    }

    /// Launch the desktop GUI application.
    ///
    /// Consumes the app — GUI owns the bridge which owns runtime access.
    pub fn run_gui(self) -> Result<(), eframe::Error> {
        let bridge = crate::gui::bridge::RuntimeBridge::new(self.daemon);
        crate::gui::app::run_desktop_app(bridge)
    }

    /// Launch the SwiftUI bridge HTTP server.
    ///
    /// Blocks the current thread serving HTTP requests.
    /// The SwiftUI app connects to this server via localhost.
    pub fn run_bridge(self) {
        crate::gui::bridge::http_server::serve(self.daemon);
    }

    /// Run the interactive CLI REPL.
    ///
    /// Creates a session for the default user and enters a read-eval-print loop.
    pub fn run_repl(&mut self) {
        use crate::runtime::adapters::Adapter;

        let sid = self.create_repl_session("cli_user");
        let mut cli = crate::runtime::adapters::cli_adapter::CliAdapter::new(
            SessionId(sid.clone()),
        )
        .with_prompt("strata> ");

        println!("Strata Runtime — Phase M7");
        println!("Type 'help' for commands, 'exit' to quit.");

        loop {
            if let Some(event) = cli.poll_input() {
                let response = self.daemon.handle_runtime_event(event);
                cli.display_response(&response);
                if !self.daemon.is_running() {
                    break;
                }
            } else {
                break;
            }
        }
    }

    /// Run a single command and print output.
    pub fn run_single_command(&mut self, input: &str) {
        let sid = self.create_repl_session("cli_user");
        let cli = crate::runtime::adapters::cli_adapter::CliAdapter::new(
            SessionId(sid.clone()),
        )
        .with_non_interactive();

        let event = RuntimeEvent::CliCommand {
            user_id: "cli_user".to_string(),
            input: input.to_string(),
            session: SessionId(sid),
        };
        let response = self.daemon.handle_runtime_event(event);
        cli.display_response(&response);
    }

    /// Create a session for the REPL / single-command user.
    fn create_repl_session(&mut self, user_id: &str) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.daemon.auth_manager().create_session(user_id, now)
    }

    /// Gracefully shut down the daemon and all subsystems.
    pub fn shutdown(&mut self) {
        self.daemon.shutdown();
    }

    /// Read-only access to the daemon (for diagnostics).
    pub fn daemon(&self) -> &StrataDaemon {
        &self.daemon
    }

    /// Mutable access to the daemon (for permission management).
    pub fn daemon_mut(&mut self) -> &mut StrataDaemon {
        &mut self.daemon
    }
}
