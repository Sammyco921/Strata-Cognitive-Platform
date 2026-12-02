//! # Config — Phase L
//!
//! Central runtime configuration for deployment environments.

/// Runtime mode for the daemon.
#[derive(Debug, Clone, PartialEq)]
pub enum DaemonMode {
    Foreground,
    Background,
}

/// Restart policy after a crash.
#[derive(Debug, Clone, PartialEq)]
pub enum RestartPolicy {
    Never,
    OnCrash,
    Always,
}

/// Central runtime configuration for deployment environments.
///
/// No dynamic execution decisions. No runtime AI behavior.
/// Purely static configuration management.
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    /// Whether the daemon runs in foreground or background.
    pub daemon_mode: DaemonMode,
    /// Logging level filter.
    pub log_level: String,
    /// Path for persistence storage.
    pub persistence_path: String,
    /// What to do when the daemon crashes.
    pub restart_policy: RestartPolicy,
    /// Whether the CLI adapter is enabled.
    pub cli_enabled: bool,
    /// Whether the UI adapter is enabled.
    pub ui_enabled: bool,
    /// Whether the message adapter is enabled.
    pub message_enabled: bool,
    /// Whether the API adapter is enabled.
    pub api_enabled: bool,
    /// Session idle timeout in seconds.
    pub session_timeout_secs: u64,
    /// Maximum number of events in the event bus queue.
    pub event_bus_max_events: usize,
    /// Whether to persist events to disk.
    pub persistence_enabled: bool,
    /// Path for log output.
    pub log_path: String,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        RuntimeConfig {
            daemon_mode: DaemonMode::Foreground,
            log_level: "info".into(),
            persistence_path: dirs_or_default(),
            restart_policy: RestartPolicy::OnCrash,
            cli_enabled: true,
            ui_enabled: false,
            message_enabled: false,
            api_enabled: false,
            session_timeout_secs: 300,
            event_bus_max_events: 10_000,
            persistence_enabled: true,
            log_path: default_log_path(),
        }
    }
}

fn dirs_or_default() -> String {
    if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata", home)
    } else {
        "/tmp/strata".to_string()
    }
}

fn default_log_path() -> String {
    if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata/strata.log", home)
    } else {
        "/tmp/strata/strata.log".to_string()
    }
}

impl RuntimeConfig {
    /// Load configuration from environment variables and defaults.
    ///
    /// Current implementation uses defaults + env var overrides.
    /// Future: load from config file.
    pub fn load() -> Self {
        let mut config = RuntimeConfig::default();

        if let Ok(val) = std::env::var("STRATA_LOG_LEVEL") {
            config.log_level = val;
        }
        if let Ok(val) = std::env::var("STRATA_PERSISTENCE_PATH") {
            config.persistence_path = val;
        }
        if let Ok(val) = std::env::var("STRATA_EVENT_BUS_MAX") {
            if let Ok(n) = val.parse::<usize>() {
                config.event_bus_max_events = n;
            }
        }
        if let Ok(val) = std::env::var("STRATA_LOG_PATH") {
            config.log_path = val;
        }
        if std::env::var("STRATA_BACKGROUND").is_ok() {
            config.daemon_mode = DaemonMode::Background;
        }

        config
    }

    /// Validate the configuration for correctness.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.event_bus_max_events == 0 {
            errors.push("event_bus_max_events must be > 0".into());
        }
        if self.session_timeout_secs == 0 {
            errors.push("session_timeout_secs must be > 0".into());
        }
        if self.persistence_path.is_empty() {
            errors.push("persistence_path must not be empty".into());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Reload configuration (currently a no-op, re-reads env).
    pub fn reload(&mut self) {
        *self = RuntimeConfig::load();
    }

    pub fn default_config() -> Self {
        RuntimeConfig::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_valid() {
        let config = RuntimeConfig::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_zero_event_bus_invalid() {
        let config = RuntimeConfig {
            event_bus_max_events: 0,
            ..RuntimeConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_zero_session_timeout_invalid() {
        let config = RuntimeConfig {
            session_timeout_secs: 0,
            ..RuntimeConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_empty_persistence_path_invalid() {
        let config = RuntimeConfig {
            persistence_path: "".into(),
            ..RuntimeConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_load_from_env() {
        std::env::set_var("STRATA_LOG_LEVEL", "debug");
        let config = RuntimeConfig::load();
        assert_eq!(config.log_level, "debug");
        std::env::remove_var("STRATA_LOG_LEVEL");
    }

    #[test]
    fn test_reload_updates() {
        let mut config = RuntimeConfig::default();
        assert_eq!(config.log_level, "info");
        std::env::set_var("STRATA_LOG_LEVEL", "trace");
        config.reload();
        assert_eq!(config.log_level, "trace");
        std::env::remove_var("STRATA_LOG_LEVEL");
    }

    #[test]
    fn test_restart_policy_default() {
        let config = RuntimeConfig::default();
        assert_eq!(config.restart_policy, RestartPolicy::OnCrash);
    }

    #[test]
    fn test_cli_enabled_by_default() {
        let config = RuntimeConfig::default();
        assert!(config.cli_enabled);
    }
}
