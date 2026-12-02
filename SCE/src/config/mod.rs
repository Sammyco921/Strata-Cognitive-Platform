use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StrataConfig {
    pub model_endpoint: Option<String>,
    pub api_key: Option<String>,
    pub storage_path: PathBuf,
    pub policy_rules_path: Option<PathBuf>,
    pub log_level: LogLevel,
    pub max_iterations: usize,
    pub interpreter_backend: InterpreterBackend,
    pub background_interval_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
        }
    }

    pub fn from_str(s: &str) -> Option<LogLevel> {
        match s.to_lowercase().as_str() {
            "error" => Some(LogLevel::Error),
            "warn" => Some(LogLevel::Warn),
            "info" => Some(LogLevel::Info),
            "debug" => Some(LogLevel::Debug),
            "trace" => Some(LogLevel::Trace),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum InterpreterBackend {
    Keyword,
    Llm,
}

impl Default for StrataConfig {
    fn default() -> Self {
        StrataConfig {
            model_endpoint: None,
            api_key: None,
            storage_path: home_dir().join(".strata").join("data"),
            policy_rules_path: None,
            log_level: LogLevel::Info,
            max_iterations: 100,
            interpreter_backend: InterpreterBackend::Keyword,
            background_interval_secs: 30,
        }
    }
}

impl StrataConfig {
    pub fn config_file_path() -> PathBuf {
        home_dir().join(".strata").join("config.toml")
    }

    pub fn load() -> Self {
        let mut config = Self::default();

        let config_path = Self::config_file_path();
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            if let Ok(file_config) = toml::from_str::<StrataConfig>(&content) {
                config = file_config;
            }
        }

        if let Ok(val) = std::env::var("STRATA_MODEL_ENDPOINT") {
            config.model_endpoint = Some(val);
        }
        if let Ok(val) = std::env::var("STRATA_API_KEY") {
            config.api_key = Some(val);
        }
        if let Ok(val) = std::env::var("STRATA_STORAGE_PATH") {
            config.storage_path = PathBuf::from(val);
        }
        if let Ok(val) = std::env::var("STRATA_POLICY_RULES_PATH") {
            config.policy_rules_path = Some(PathBuf::from(val));
        }
        if let Ok(val) = std::env::var("STRATA_LOG_LEVEL") {
            if let Some(level) = LogLevel::from_str(&val) {
                config.log_level = level;
            }
        }
        if let Ok(val) = std::env::var("STRATA_MAX_ITERATIONS") {
            if let Ok(n) = val.parse::<usize>() {
                config.max_iterations = n;
            }
        }
        if let Ok(val) = std::env::var("STRATA_INTERPRETER_BACKEND") {
            match val.to_lowercase().as_str() {
                "llm" => config.interpreter_backend = InterpreterBackend::Llm,
                _ => config.interpreter_backend = InterpreterBackend::Keyword,
            }
        }

        config
    }

    pub fn ensure_storage_dir(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.storage_path)?;
        std::fs::create_dir_all(self.storage_path.join("snapshots"))?;
        Ok(())
    }
}

fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = StrataConfig::default();
        assert_eq!(config.log_level, LogLevel::Info);
        assert_eq!(config.max_iterations, 100);
        assert_eq!(config.interpreter_backend, InterpreterBackend::Keyword);
        assert!(config.model_endpoint.is_none());
    }

    #[test]
    fn test_config_file_path() {
        let path = StrataConfig::config_file_path();
        assert!(path.ends_with("config.toml"));
        assert!(path.to_string_lossy().contains(".strata"));
    }

    #[test]
    fn test_log_level_roundtrip() {
        for level in &[LogLevel::Error, LogLevel::Warn, LogLevel::Info, LogLevel::Debug, LogLevel::Trace] {
            assert_eq!(LogLevel::from_str(level.as_str()), Some(level.clone()));
        }
    }

    #[test]
    fn test_log_level_invalid() {
        assert_eq!(LogLevel::from_str("invalid"), None);
    }

    #[test]
    fn test_config_serialization_roundtrip() {
        let config = StrataConfig::default();
        let json = serde_json::to_string(&config).unwrap();
        let parsed: StrataConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, parsed);
    }

    #[test]
    fn test_config_toml_roundtrip() {
        let config = StrataConfig::default();
        let toml_str = toml::to_string(&config).unwrap();
        let parsed: StrataConfig = toml::from_str(&toml_str).unwrap();
        assert_eq!(config, parsed);
    }

    #[test]
    fn test_env_override_storage_path() {
        std::env::set_var("STRATA_STORAGE_PATH", "/tmp/strata_test_storage");
        let config = StrataConfig::load();
        assert_eq!(config.storage_path, PathBuf::from("/tmp/strata_test_storage"));
        std::env::remove_var("STRATA_STORAGE_PATH");
    }

    #[test]
    fn test_env_override_log_level() {
        std::env::set_var("STRATA_LOG_LEVEL", "debug");
        let config = StrataConfig::load();
        assert_eq!(config.log_level, LogLevel::Debug);
        std::env::remove_var("STRATA_LOG_LEVEL");
    }

    #[test]
    fn test_env_override_max_iterations() {
        std::env::set_var("STRATA_MAX_ITERATIONS", "50");
        let config = StrataConfig::load();
        assert_eq!(config.max_iterations, 50);
        std::env::remove_var("STRATA_MAX_ITERATIONS");
    }
}