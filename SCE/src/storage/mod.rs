use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

use crate::cognition::session::types::Session;
use crate::cognition::snapshot::types::Snapshot;
use crate::error::{StorageError, Suggestion};
use crate::kernel::SequencedEvent;

pub trait Storage: Send + Sync {
    fn append_event(&self, event: &SequencedEvent) -> Result<(), StorageError>;
    fn load_events(&self) -> Result<Vec<SequencedEvent>, StorageError>;
    fn save_snapshot(&self, snapshot: &Snapshot) -> Result<(), StorageError>;
    fn load_snapshot(&self, id: &str) -> Result<Option<Snapshot>, StorageError>;
    fn save_session(&self, session: &Session) -> Result<(), StorageError>;
    fn load_session(&self, id: &str) -> Result<Option<Session>, StorageError>;
}

pub struct FileStorage {
    base_path: PathBuf,
}

impl FileStorage {
    pub fn new(base_path: PathBuf) -> Self {
        FileStorage { base_path }
    }

    fn events_path(&self) -> PathBuf {
        self.base_path.join("events.jsonl")
    }

    fn snapshots_dir(&self) -> PathBuf {
        self.base_path.join("snapshots")
    }

    fn sessions_dir(&self) -> PathBuf {
        self.base_path.join("sessions")
    }

    fn ensure_dirs(&self) -> Result<(), StorageError> {
        fs::create_dir_all(&self.base_path).map_err(|e| StorageError::IoError {
            path: self.base_path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::CheckConfig("storage_path".into()),
        })?;
        fs::create_dir_all(self.snapshots_dir()).map_err(|e| StorageError::IoError {
            path: self.snapshots_dir().to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::CheckConfig("storage_path".into()),
        })?;
        fs::create_dir_all(self.sessions_dir()).map_err(|e| StorageError::IoError {
            path: self.sessions_dir().to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::CheckConfig("storage_path".into()),
        })?;
        Ok(())
    }
}

impl Storage for FileStorage {
    fn append_event(&self, event: &SequencedEvent) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let path = self.events_path();
        let json = serde_json::to_string(event).map_err(|e| StorageError::SerializationError {
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| StorageError::IoError {
                path: path.to_string_lossy().to_string(),
                reason: e.to_string(),
                suggestion: Suggestion::Retry,
            })?;

        writeln!(file, "{}", json).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        Ok(())
    }

    fn load_events(&self) -> Result<Vec<SequencedEvent>, StorageError> {
        let path = self.events_path();
        if !path.exists() {
            return Ok(Vec::new());
        }

        let file = File::open(&path).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        let reader = BufReader::new(file);
        let mut events = Vec::new();

        for (i, line) in reader.lines().enumerate() {
            let line = line.map_err(|e| StorageError::IoError {
                path: path.to_string_lossy().to_string(),
                reason: e.to_string(),
                suggestion: Suggestion::Retry,
            })?;

            if line.trim().is_empty() {
                continue;
            }

            let event: SequencedEvent = serde_json::from_str(&line).map_err(|_| {
                StorageError::CorruptionDetected {
                    offset: i as u64,
                    suggestion: Suggestion::DidYouMean("check JSONL format".into()),
                }
            })?;

            events.push(event);
        }

        Ok(events)
    }

    fn save_snapshot(&self, snapshot: &Snapshot) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let path = self.snapshots_dir().join(format!("{}.json", snapshot.snapshot_id));
        let json = serde_json::to_string_pretty(snapshot).map_err(|e| StorageError::SerializationError {
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        fs::write(&path, json).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        Ok(())
    }

    fn load_snapshot(&self, id: &str) -> Result<Option<Snapshot>, StorageError> {
        let path = self.snapshots_dir().join(format!("{}.json", id));
        if !path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(&path).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        let snapshot: Snapshot = serde_json::from_str(&content).map_err(|e| StorageError::SerializationError {
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        Ok(Some(snapshot))
    }

    fn save_session(&self, session: &Session) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let path = self.sessions_dir().join(format!("{}.json", session.session_id));
        let json = serde_json::to_string_pretty(session).map_err(|e| StorageError::SerializationError {
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        fs::write(&path, json).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        Ok(())
    }

    fn load_session(&self, id: &str) -> Result<Option<Session>, StorageError> {
        let path = self.sessions_dir().join(format!("{}.json", id));
        if !path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(&path).map_err(|e| StorageError::IoError {
            path: path.to_string_lossy().to_string(),
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        let session: Session = serde_json::from_str(&content).map_err(|e| StorageError::SerializationError {
            reason: e.to_string(),
            suggestion: Suggestion::Retry,
        })?;

        Ok(Some(session))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::{Event, SequencedEvent};

    fn test_storage() -> FileStorage {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "strata_test_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        FileStorage::new(dir)
    }

    fn make_event(seq: u64) -> SequencedEvent {
        SequencedEvent::from_seq(seq, Event::CreateNode {
            id: seq,
            node_type: "test".to_string(),
        })
    }

    #[test]
    fn test_append_and_load_events() {
        let storage = test_storage();
        let e1 = make_event(1);
        let e2 = make_event(2);

        storage.append_event(&e1).unwrap();
        storage.append_event(&e2).unwrap();

        let loaded = storage.load_events().unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0], e1);
        assert_eq!(loaded[1], e2);
    }

    #[test]
    fn test_load_events_empty() {
        let storage = test_storage();
        let loaded = storage.load_events().unwrap();
        assert!(loaded.is_empty());
    }

    #[test]
    fn test_save_and_load_snapshot() {
        let storage = test_storage();
        let snapshot = Snapshot::new("snap1", 5, "abc123", Default::default(), Default::default());

        storage.save_snapshot(&snapshot).unwrap();
        let loaded = storage.load_snapshot("snap1").unwrap();
        assert!(loaded.is_some());
        assert_eq!(loaded.unwrap(), snapshot);
    }

    #[test]
    fn test_load_snapshot_not_found() {
        let storage = test_storage();
        let loaded = storage.load_snapshot("nonexistent").unwrap();
        assert!(loaded.is_none());
    }

    #[test]
    fn test_save_and_load_session() {
        let storage = test_storage();
        let session = Session::new("sess1");

        storage.save_session(&session).unwrap();
        let loaded = storage.load_session("sess1").unwrap();
        assert!(loaded.is_some());
        assert_eq!(loaded.unwrap(), session);
    }

    #[test]
    fn test_load_session_not_found() {
        let storage = test_storage();
        let loaded = storage.load_session("nonexistent").unwrap();
        assert!(loaded.is_none());
    }

    #[test]
    fn test_events_persist_across_restart() {
        let dir = std::env::temp_dir().join(format!("strata_restart_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        {
            let storage = FileStorage::new(dir.clone());
            storage.append_event(&make_event(1)).unwrap();
            storage.append_event(&make_event(2)).unwrap();
            storage.append_event(&make_event(3)).unwrap();
        }

        {
            let storage = FileStorage::new(dir.clone());
            let loaded = storage.load_events().unwrap();
            assert_eq!(loaded.len(), 3);
        }

        let _ = fs::remove_dir_all(&dir);
    }
}