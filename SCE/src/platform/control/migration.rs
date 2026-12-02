//! Migration tracking — Legacy to Controlled mode transition.
//!
//! See Phase 1.5 Operational Contract Layer Spec — Section 8.

/// Metrics tracking migration progress from Legacy to Controlled execution modes.
#[derive(Debug, Clone, Default)]
pub struct MigrationMetrics {
    /// Total events recorded in Legacy mode.
    pub total_legacy_events: u64,
    /// Total events recorded in Controlled mode.
    pub total_controlled_events: u64,
    /// Deprecation warnings emitted by Legacy mode bypasses.
    pub legacy_bypass_warnings: u64,
    /// Controlled mode violations detected.
    pub controlled_violations: u64,
    /// Sequence of the most recent Legacy-mode event.
    pub last_legacy_sequence: u64,
}

impl MigrationMetrics {
    /// Percentage of all events that were executed in Controlled mode.
    ///
    /// Returns 100% when no events have been recorded (vacuous truth).
    pub fn migration_progress_pct(&self) -> f64 {
        let total = self.total_legacy_events + self.total_controlled_events;
        if total == 0 {
            return 100.0;
        }
        (self.total_controlled_events as f64 / total as f64) * 100.0
    }

    /// True if migration is complete:
    /// - Zero Legacy mode events
    /// - Zero Controlled mode violations
    pub fn is_migration_complete(&self) -> bool {
        self.total_legacy_events == 0 && self.controlled_violations == 0
    }

    /// Record a Legacy mode event.
    pub fn record_legacy(&mut self, sequence: u64) {
        self.total_legacy_events += 1;
        self.last_legacy_sequence = sequence;
    }

    /// Record a Controlled mode event.
    pub fn record_controlled(&mut self) {
        self.total_controlled_events += 1;
    }

    /// Record a bypass warning emitted during Legacy mode.
    pub fn record_bypass_warning(&mut self) {
        self.legacy_bypass_warnings += 1;
    }

    /// Record a Controlled mode invariant violation.
    pub fn record_violation(&mut self) {
        self.controlled_violations += 1;
    }
}
