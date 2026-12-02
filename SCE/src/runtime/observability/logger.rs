//! # Logger — Phase L
//!
//! Production logging system.
//!
//! ## Features
//!
//! - Structured logs
//! - Event stream mirroring
//! - Error trace capture
//! - Execution trace export
//!
//! ## Rules
//!
//! - Must never affect execution path
//! - Purely observational

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Severity level for log entries.
#[derive(Debug, Clone, PartialEq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

/// A single structured log entry.
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: u64,
    pub level: LogLevel,
    pub module: String,
    pub message: String,
}

impl LogEntry {
    pub fn new(level: LogLevel, module: &str, message: &str) -> Self {
        LogEntry {
            timestamp: now_millis(),
            level,
            module: module.to_string(),
            message: message.to_string(),
        }
    }

    /// Format as a structured log line.
    pub fn format(&self) -> String {
        format!(
            "[{}] [{}] [{}] {}\n",
            self.timestamp,
            self.level.as_str(),
            self.module,
            self.message
        )
    }
}

/// Production logger that writes structured logs.
pub struct Logger {
    log_path: Option<String>,
    entries: Vec<LogEntry>,
    max_entries: usize,
}

impl Logger {
    pub fn new() -> Self {
        Logger {
            log_path: None,
            entries: Vec::new(),
            max_entries: 10_000,
        }
    }

    /// Set the log file path. If set, logs are written to file.
    pub fn with_path(mut self, path: &str) -> Self {
        self.log_path = Some(path.to_string());
        self
    }

    /// Set the maximum number of in-memory entries.
    pub fn with_max_entries(mut self, max: usize) -> Self {
        self.max_entries = max;
        self
    }

    /// Log a message at the given level.
    pub fn log(&mut self, level: LogLevel, module: &str, message: &str) {
        let entry = LogEntry::new(level, module, message);

        // Write to file if configured
        if let Some(ref path) = self.log_path {
            if let Some(parent) = Path::new(path).parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = file.write_all(entry.format().as_bytes());
            }
        }

        // Keep in memory with bounded capacity
        if self.entries.len() >= self.max_entries {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }

    pub fn trace(&mut self, module: &str, message: &str) {
        self.log(LogLevel::Trace, module, message);
    }

    pub fn debug(&mut self, module: &str, message: &str) {
        self.log(LogLevel::Debug, module, message);
    }

    pub fn info(&mut self, module: &str, message: &str) {
        self.log(LogLevel::Info, module, message);
    }

    pub fn warn(&mut self, module: &str, message: &str) {
        self.log(LogLevel::Warn, module, message);
    }

    pub fn error(&mut self, module: &str, message: &str) {
        self.log(LogLevel::Error, module, message);
    }

    /// Export all recent log entries.
    pub fn export_logs(&self) -> Vec<LogEntry> {
        self.entries.clone()
    }

    /// Export logs as a formatted string.
    pub fn export_trace(&self) -> String {
        self.entries
            .iter()
            .map(|e| e.format())
            .collect::<Vec<_>>()
            .join("")
    }

    /// Rotate logs by clearing in-memory entries.
    pub fn rotate_logs(&mut self) {
        self.entries.clear();
    }

    /// Return the number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(std::time::Duration::from_secs(0))
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_entry_format() {
        let entry = LogEntry::new(LogLevel::Info, "test", "hello world");
        let formatted = entry.format();
        assert!(formatted.contains("INFO"));
        assert!(formatted.contains("test"));
        assert!(formatted.contains("hello world"));
    }

    #[test]
    fn test_logger_basic() {
        let mut logger = Logger::new();
        logger.info("test", "hello");
        assert_eq!(logger.len(), 1);
    }

    #[test]
    fn test_logger_max_entries() {
        let mut logger = Logger::new().with_max_entries(5);
        for i in 0..10 {
            logger.info("test", &format!("entry {}", i));
        }
        assert_eq!(logger.len(), 5);
    }

    #[test]
    fn test_logger_levels() {
        let mut logger = Logger::new();
        logger.trace("t", "trace msg");
        logger.debug("d", "debug msg");
        logger.info("i", "info msg");
        logger.warn("w", "warn msg");
        logger.error("e", "error msg");
        assert_eq!(logger.len(), 5);
    }

    #[test]
    fn test_export_logs() {
        let mut logger = Logger::new();
        logger.info("test", "msg1");
        logger.warn("test", "msg2");
        let logs = logger.export_logs();
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].message, "msg1");
    }

    #[test]
    fn test_rotate_logs() {
        let mut logger = Logger::new();
        logger.info("test", "msg");
        assert_eq!(logger.len(), 1);
        logger.rotate_logs();
        assert!(logger.is_empty());
    }

    #[test]
    fn test_export_trace() {
        let mut logger = Logger::new();
        logger.info("mod", "line1");
        logger.error("mod", "line2");
        let trace = logger.export_trace();
        assert!(trace.contains("line1"));
        assert!(trace.contains("line2"));
    }
}
