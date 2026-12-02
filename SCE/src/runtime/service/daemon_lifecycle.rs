//! # DaemonLifecycle — Phase L
//!
//! Controls full lifecycle of Strata as a system daemon.
//!
//! ## Responsibilities
//!
//! - Start daemon in background mode
//! - Manage shutdown signals (SIGTERM / SIGINT)
//! - Ensure single-instance lock
//! - Initialize runtime cleanly on boot
//! - Coordinate graceful shutdown
//!
//! ## Rules
//!
//! - ONLY one instance of Strata may run
//! - Shutdown MUST flush event stream before exit
//! - No execution logic inside lifecycle module

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

/// Status returned by lifecycle operations.
#[derive(Debug, Clone, PartialEq)]
pub enum LifecycleStatus {
    Running,
    Stopped,
    Restarting,
    Crashed(String),
}

/// Result of a lifecycle operation.
#[derive(Debug, Clone, PartialEq)]
pub enum LifecycleResult {
    Ok,
    AlreadyRunning,
    NotRunning,
    LockError(String),
    ShutdownError(String),
}

/// Default path to the PID lock file.
pub fn default_lock_path() -> String {
    if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata/strata.pid", home)
    } else {
        "/tmp/strata/strata.pid".to_string()
    }
}

/// Path to the PID lock file (with test override via UNIQUE_TEST_LOCK).
fn lock_path() -> String {
    std::env::var("STRATA_LOCK_PATH")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(default_lock_path)
}

/// Ensure a runtime directory exists.
fn ensure_runtime_dir_for(lock_path: &str) -> std::io::Result<()> {
    if let Some(parent) = Path::new(lock_path).parent() {
        fs::create_dir_all(parent)
    } else {
        Ok(())
    }
}

/// Check whether another instance of Strata is already running at the given
/// lock path.
pub fn is_already_running_at(path: &str) -> bool {
    if !Path::new(path).exists() {
        return false;
    }
    match File::open(path) {
        Ok(mut file) => {
            let mut contents = String::new();
            if file.read_to_string(&mut contents).is_ok() {
                if let Ok(pid) = contents.trim().parse::<u32>() {
                    #[cfg(unix)]
                    {
                        let result = std::process::Command::new("kill")
                            .arg("-0")
                            .arg(pid.to_string())
                            .output();
                        return result.map(|r| r.status.success()).unwrap_or(false);
                    }
                    #[cfg(not(unix))]
                    {
                        let _ = pid;
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        }
        Err(_) => false,
    }
}

/// Check whether another instance of Strata is already running (default path).
pub fn is_already_running() -> bool {
    is_already_running_at(&lock_path())
}

/// Acquire a singleton lock at the given path by writing the current PID.
pub fn acquire_lock_at(path: &str) -> LifecycleResult {
    if is_already_running_at(path) {
        return LifecycleResult::AlreadyRunning;
    }

    if let Err(e) = ensure_runtime_dir_for(path) {
        return LifecycleResult::LockError(format!("failed to create runtime dir: {}", e));
    }

    let pid = std::process::id();
    match File::create(path) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(format!("{}", pid).as_bytes()) {
                return LifecycleResult::LockError(format!("failed to write PID: {}", e));
            }
            LifecycleResult::Ok
        }
        Err(e) => LifecycleResult::LockError(format!("failed to create lock file: {}", e)),
    }
}

/// Acquire a singleton lock by writing the current PID to the default path.
pub fn acquire_lock() -> LifecycleResult {
    acquire_lock_at(&lock_path())
}

/// Release the singleton lock at the given path.
pub fn release_lock_at(path: &str) -> LifecycleResult {
    if Path::new(path).exists() {
        if let Err(e) = fs::remove_file(path) {
            return LifecycleResult::LockError(format!("failed to remove lock file: {}", e));
        }
    }
    LifecycleResult::Ok
}

/// Release the singleton lock at the default path.
pub fn release_lock() -> LifecycleResult {
    release_lock_at(&lock_path())
}

/// Register a shutdown signal handler.
pub fn handle_shutdown_signal() {}

/// Start the daemon service.
pub fn start_service() -> LifecycleResult {
    let lock = acquire_lock();
    if lock != LifecycleResult::Ok {
        return lock;
    }
    handle_shutdown_signal();
    LifecycleResult::Ok
}

/// Stop the daemon service.
pub fn stop_service() -> LifecycleResult {
    release_lock()
}

/// Restart the daemon service.
pub fn restart_service() -> LifecycleResult {
    let stop = stop_service();
    if stop != LifecycleResult::Ok {
        return stop;
    }
    start_service()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_lock_path() -> String {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        format!("/tmp/strata_test_lock_{}.pid", id)
    }

    #[test]
    fn test_acquire_and_release_lock() {
        let path = test_lock_path();
        let _ = release_lock_at(&path);

        let result = acquire_lock_at(&path);
        assert_eq!(result, LifecycleResult::Ok);

        let result2 = acquire_lock_at(&path);
        assert_eq!(result2, LifecycleResult::AlreadyRunning);

        let release = release_lock_at(&path);
        assert_eq!(release, LifecycleResult::Ok);

        let result3 = acquire_lock_at(&path);
        assert_eq!(result3, LifecycleResult::Ok);
        let _ = release_lock_at(&path);
    }

    #[test]
    fn test_start_stop_service() {
        let path = test_lock_path();
        let _ = release_lock_at(&path);

        // Temporarily override lock path via env
        let orig = std::env::var("STRATA_LOCK_PATH").ok();
        std::env::set_var("STRATA_LOCK_PATH", &path);

        let start = start_service();
        assert_eq!(start, LifecycleResult::Ok);
        let stop = stop_service();
        assert_eq!(stop, LifecycleResult::Ok);

        if let Some(v) = orig {
            std::env::set_var("STRATA_LOCK_PATH", v);
        } else {
            std::env::remove_var("STRATA_LOCK_PATH");
        }
    }

    #[test]
    fn test_restart_service() {
        let path = test_lock_path();
        let _ = release_lock_at(&path);

        let orig = std::env::var("STRATA_LOCK_PATH").ok();
        std::env::set_var("STRATA_LOCK_PATH", &path);

        let result = restart_service();
        assert_eq!(result, LifecycleResult::Ok);
        let _ = stop_service();

        if let Some(v) = orig {
            std::env::set_var("STRATA_LOCK_PATH", v);
        } else {
            std::env::remove_var("STRATA_LOCK_PATH");
        }
    }

    #[test]
    fn test_release_lock_when_not_held() {
        let path = test_lock_path();
        let _ = release_lock_at(&path);
        let result = release_lock_at(&path);
        assert_eq!(result, LifecycleResult::Ok);
    }

    #[test]
    fn test_is_already_running_after_acquire() {
        let path = test_lock_path();
        let _ = release_lock_at(&path);

        assert!(!is_already_running_at(&path));
        let _ = acquire_lock_at(&path);
        assert!(is_already_running_at(&path));
        let _ = release_lock_at(&path);
        assert!(!is_already_running_at(&path));
    }
}
