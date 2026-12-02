//! # HealthMonitor — Phase L
//!
//! System-level health tracking (NOT execution logic).
//!
//! ## Monitors
//!
//! - Event queue backlog
//! - Execution latency
//! - Crash frequency
//! - Memory usage (lightweight)
//! - Daemon responsiveness
//!
//! ## Rules
//!
//! - NEVER executes tasks
//! - NEVER touches ControlLayer
//! - ONLY observes runtime metrics

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Severity of a detected health issue.
#[derive(Debug, Clone, PartialEq)]
pub enum HealthSeverity {
    Ok,
    Warning,
    Critical,
}

/// A single health metric snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthMetric {
    pub name: String,
    pub value: f64,
    pub severity: HealthSeverity,
    pub timestamp: u64,
}

/// Overall health status of the daemon.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthStatus {
    pub metrics: Vec<HealthMetric>,
    pub overall: HealthSeverity,
    pub degraded: bool,
    pub crash_count: u64,
}

/// Tracks runtime health metrics.
///
/// ONLY observes — never executes tasks or touches ControlLayer.
pub struct HealthMonitor {
    start_time: u64,
    crash_count: u64,
    max_backlog_warn: usize,
    max_backlog_critical: usize,
    max_latency_warn_ms: u64,
    max_latency_critical_ms: u64,
}

impl HealthMonitor {
    pub fn new() -> Self {
        HealthMonitor {
            start_time: now_secs(),
            crash_count: 0,
            max_backlog_warn: 1000,
            max_backlog_critical: 5000,
            max_latency_warn_ms: 1000,
            max_latency_critical_ms: 5000,
        }
    }

    /// Record a detected crash.
    pub fn record_crash(&mut self) {
        self.crash_count += 1;
    }

    /// Collect current health metrics.
    ///
    /// Takes runtime observations and produces a HealthStatus.
    pub fn collect_health_metrics(
        &self,
        queue_backlog: usize,
        last_execution_latency_ms: u64,
    ) -> HealthStatus {
        let mut metrics = Vec::new();

        // Uptime
        let uptime = now_secs() - self.start_time;
        metrics.push(HealthMetric {
            name: "uptime_secs".into(),
            value: uptime as f64,
            severity: HealthSeverity::Ok,
            timestamp: now_secs(),
        });

        // Queue backlog
        let backlog_severity = if queue_backlog > self.max_backlog_critical {
            HealthSeverity::Critical
        } else if queue_backlog > self.max_backlog_warn {
            HealthSeverity::Warning
        } else {
            HealthSeverity::Ok
        };
        metrics.push(HealthMetric {
            name: "queue_backlog".into(),
            value: queue_backlog as f64,
            severity: backlog_severity,
            timestamp: now_secs(),
        });

        // Execution latency
        let latency_severity = if last_execution_latency_ms > self.max_latency_critical_ms {
            HealthSeverity::Critical
        } else if last_execution_latency_ms > self.max_latency_warn_ms {
            HealthSeverity::Warning
        } else {
            HealthSeverity::Ok
        };
        metrics.push(HealthMetric {
            name: "execution_latency_ms".into(),
            value: last_execution_latency_ms as f64,
            severity: latency_severity,
            timestamp: now_secs(),
        });

        // Crash count
        let crash_severity = if self.crash_count > 5 {
            HealthSeverity::Critical
        } else if self.crash_count > 0 {
            HealthSeverity::Warning
        } else {
            HealthSeverity::Ok
        };
        metrics.push(HealthMetric {
            name: "crash_count".into(),
            value: self.crash_count as f64,
            severity: crash_severity,
            timestamp: now_secs(),
        });

        // Determine overall health
        let has_critical = metrics.iter().any(|m| m.severity == HealthSeverity::Critical);
        let has_warning = metrics.iter().any(|m| m.severity == HealthSeverity::Warning);
        let overall = if has_critical {
            HealthSeverity::Critical
        } else if has_warning {
            HealthSeverity::Warning
        } else {
            HealthSeverity::Ok
        };

        HealthStatus {
            degraded: has_warning || has_critical,
            crash_count: self.crash_count,
            overall,
            metrics,
        }
    }

    /// Detect whether the daemon is in a degraded state.
    pub fn detect_degradation(&self, health: &HealthStatus) -> bool {
        health.degraded
    }

    /// Emit a health event (returns a string representation).
    ///
    /// In production, this would write to the observability logger.
    pub fn emit_health_event(&self, health: &HealthStatus) -> String {
        format!(
            "[health] overall={:?} degraded={} crashes={} metrics={}",
            health.overall,
            health.degraded,
            health.crash_count,
            health.metrics.len()
        )
    }

    /// Trigger a safe restart if health conditions warrant it.
    ///
    /// Only suggests restart — does NOT perform it.
    /// Returns true if a restart is recommended.
    pub fn trigger_safe_restart_if_needed(&self, health: &HealthStatus) -> bool {
        health.overall == HealthSeverity::Critical && self.crash_count > 3
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::from_secs(0))
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_health_ok() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(0, 0);
        assert_eq!(health.overall, HealthSeverity::Ok);
        assert!(!health.degraded);
    }

    #[test]
    fn test_queue_backlog_warning() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(2000, 0);
        assert!(health.metrics.iter().any(|m| m.severity == HealthSeverity::Warning));
    }

    #[test]
    fn test_queue_backlog_critical() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(10_000, 0);
        assert!(health.metrics.iter().any(|m| m.severity == HealthSeverity::Critical));
    }

    #[test]
    fn test_latency_warning() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(0, 2000);
        assert!(health.metrics.iter().any(|m| m.severity == HealthSeverity::Warning));
    }

    #[test]
    fn test_crash_count_tracking() {
        let mut monitor = HealthMonitor::new();
        monitor.record_crash();
        monitor.record_crash();
        let health = monitor.collect_health_metrics(0, 0);
        assert_eq!(health.crash_count, 2);
    }

    #[test]
    fn test_detect_degradation() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(10_000, 0);
        assert!(monitor.detect_degradation(&health));
    }

    #[test]
    fn test_restart_not_needed_when_healthy() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(0, 0);
        assert!(!monitor.trigger_safe_restart_if_needed(&health));
    }

    #[test]
    fn test_restart_needed_after_crashes() {
        let mut monitor = HealthMonitor::new();
        for _ in 0..5 {
            monitor.record_crash();
        }
        let health = monitor.collect_health_metrics(10_000, 10_000);
        assert!(monitor.trigger_safe_restart_if_needed(&health));
    }

    #[test]
    fn test_emit_health_event() {
        let monitor = HealthMonitor::new();
        let health = monitor.collect_health_metrics(0, 0);
        let event = monitor.emit_health_event(&health);
        assert!(event.contains("overall"));
        assert!(event.contains("metrics"));
    }
}
