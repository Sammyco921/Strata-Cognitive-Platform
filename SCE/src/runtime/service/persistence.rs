//! # Persistence — Phase L
//!
//! Persistent storage layer for runtime continuity.
//!
//! ## Stores
//!
//! - Event log snapshots
//! - Session state snapshots
//! - Execution state checkpoints
//! - Crash recovery metadata
//!
//! ## Rules
//!
//! - Append-only where possible
//! - No rewriting past events
//! - Recovery must be deterministic
//! - Corruption must trigger safe fallback (not partial resume)

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

/// Result of a persistence operation.
#[derive(Debug, Clone, PartialEq)]
pub enum PersistResult {
    Ok,
    IoError(String),
    Corrupted(String),
}

/// Capture of the last known state for recovery.
#[derive(Debug, Clone, PartialEq)]
pub struct StateSnapshot {
    pub version: u64,
    pub event_count: u64,
    pub session_count: usize,
    pub timestamp: u64,
}

/// Persistent storage for runtime state.
///
/// Uses append-only event log with periodic checkpoints.
pub struct PersistenceStore {
    base_path: String,
}

impl PersistenceStore {
    pub fn new(base_path: &str) -> Self {
        PersistenceStore {
            base_path: base_path.to_string(),
        }
    }

    /// Ensure all storage directories exist.
    pub fn initialize(&self) -> PersistResult {
        let dirs = [
            &self.base_path,
            &format!("{}/events", self.base_path),
            &format!("{}/checkpoints", self.base_path),
            &format!("{}/sessions", self.base_path),
        ];
        for dir in &dirs {
            if let Err(e) = fs::create_dir_all(dir) {
                return PersistResult::IoError(format!("failed to create dir {}: {}", dir, e));
            }
        }
        PersistResult::Ok
    }

    /// Persist a batch of events to the append-only event log.
    pub fn persist_event_batch(&self, batch_id: &str, data: &[u8]) -> PersistResult {
        let path = format!("{}/events/{}.log", self.base_path, batch_id);
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(data) {
                    return PersistResult::IoError(format!("write error: {}", e));
                }
                PersistResult::Ok
            }
            Err(e) => PersistResult::IoError(format!("open error: {}", e)),
        }
    }

    /// Load the last persisted state for recovery.
    pub fn load_last_state(&self) -> Option<StateSnapshot> {
        let path = format!("{}/checkpoints/latest.json", self.base_path);
        if !Path::new(&path).exists() {
            return None;
        }
        match File::open(&path) {
            Ok(mut file) => {
                let mut contents = String::new();
                if file.read_to_string(&mut contents).is_ok() {
                    // Parse JSON manually for simplicity
                    let version = contents
                        .lines()
                        .find(|l| l.contains("\"version\""))
                        .and_then(|l| l.split(':').nth(1))
                        .and_then(|s| s.trim().trim_matches(',').parse::<u64>().ok());
                    let event_count = contents
                        .lines()
                        .find(|l| l.contains("\"event_count\""))
                        .and_then(|l| l.split(':').nth(1))
                        .and_then(|s| s.trim().trim_matches(',').parse::<u64>().ok());

                    match (version, event_count) {
                        (Some(v), Some(ec)) => Some(StateSnapshot {
                            version: v,
                            event_count: ec,
                            session_count: 0,
                            timestamp: 0,
                        }),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            Err(_) => None,
        }
    }

    /// Save a checkpoint of current state.
    pub fn save_checkpoint(&self, snapshot: &StateSnapshot) -> PersistResult {
        self.initialize();
        let path = format!("{}/checkpoints/latest.json", self.base_path);
        let json = format!(
            "{{\n  \"version\": {},\n  \"event_count\": {},\n  \"session_count\": {},\n  \"timestamp\": {}\n}}\n",
            snapshot.version, snapshot.event_count, snapshot.session_count, snapshot.timestamp
        );
        match File::create(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(json.as_bytes()) {
                    return PersistResult::IoError(format!("write error: {}", e));
                }
                PersistResult::Ok
            }
            Err(e) => PersistResult::IoError(format!("create error: {}", e)),
        }
    }

    /// Recover from the last persisted checkpoint.
    ///
    /// Returns the recovered snapshot or an error if recovery fails.
    pub fn recover_from_last_checkpoint(&self) -> Result<StateSnapshot, PersistResult> {
        match self.load_last_state() {
            Some(snapshot) => {
                // Validate integrity before returning
                if snapshot.version == 0 {
                    return Err(PersistResult::Corrupted(
                        "checkpoint version is 0, possible corruption".into(),
                    ));
                }
                Ok(snapshot)
            }
            None => Err(PersistResult::Corrupted(
                "no checkpoint found for recovery".into(),
            )),
        }
    }

    /// Validate the integrity of persisted state.
    ///
    /// Checks that all required files and directories exist
    /// and are in a consistent state.
    /// Return the base path for this store.
    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    pub fn validate_state_integrity(&self) -> PersistResult {
        let required = [
            &format!("{}/events", self.base_path),
            &format!("{}/checkpoints", self.base_path),
            &format!("{}/sessions", self.base_path),
        ];
        for dir in &required {
            if !Path::new(dir).is_dir() {
                return PersistResult::Corrupted(format!("missing directory: {}", dir));
            }
        }
        PersistResult::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_store() -> PersistenceStore {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        PersistenceStore::new(&format!("/tmp/strata_test_persist_{}", id))
    }

    #[test]
    fn test_initialize_creates_dirs() {
        let store = test_store();
        let _ = fs::remove_dir_all(store.base_path());
        assert_eq!(store.initialize(), PersistResult::Ok);
        assert!(Path::new(&format!("{}/events", store.base_path())).is_dir());
        let _ = fs::remove_dir_all(store.base_path());
    }

    #[test]
    fn test_persist_and_load_checkpoint() {
        let store = test_store();
        let _ = fs::remove_dir_all(store.base_path());
        store.initialize();

        let snapshot = StateSnapshot {
            version: 1,
            event_count: 42,
            session_count: 3,
            timestamp: 1000,
        };
        assert_eq!(store.save_checkpoint(&snapshot), PersistResult::Ok);

        let loaded = store.load_last_state().unwrap();
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.event_count, 42);

        let _ = fs::remove_dir_all(store.base_path());
    }

    #[test]
    fn test_recover_from_valid_checkpoint() {
        let store = test_store();
        let _ = fs::remove_dir_all(store.base_path());
        store.initialize();

        let snapshot = StateSnapshot {
            version: 2,
            event_count: 100,
            session_count: 5,
            timestamp: 2000,
        };
        store.save_checkpoint(&snapshot);

        let recovered = store.recover_from_last_checkpoint().unwrap();
        assert_eq!(recovered.version, 2);
        assert_eq!(recovered.event_count, 100);

        let _ = fs::remove_dir_all(store.base_path());
    }

    #[test]
    fn test_recover_from_missing_checkpoint_fails() {
        let store = PersistenceStore::new("/tmp/strata_test_nonexistent");
        let _ = fs::remove_dir_all("/tmp/strata_test_nonexistent");
        let result = store.recover_from_last_checkpoint();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_integrity() {
        let store = test_store();
        let _ = fs::remove_dir_all(store.base_path());
        store.initialize();
        assert_eq!(store.validate_state_integrity(), PersistResult::Ok);
        let _ = fs::remove_dir_all(store.base_path());
    }

    #[test]
    fn test_validate_integrity_fails_on_missing_dirs() {
        let store = PersistenceStore::new("/tmp/strata_test_missing");
        let _ = fs::remove_dir_all("/tmp/strata_test_missing");
        let result = store.validate_state_integrity();
        assert!(matches!(result, PersistResult::Corrupted(_)));
    }
}
