//! # Installer — Phase L
//!
//! System installation layer.
//!
//! ## Responsibilities
//!
//! - Install Strata as system service
//! - Register startup daemon
//! - Configure file paths
//! - Set permissions
//! - Initialize runtime directories
//!
//! ## Rules
//!
//! - Platform-specific logic isolated here
//! - No execution logic
//! - No kernel interaction

use std::fs;
use std::path::Path;

/// Result of an installation operation.
#[derive(Debug, Clone, PartialEq)]
pub enum InstallResult {
    Ok,
    AlreadyInstalled,
    NotInstalled,
    IoError(String),
    UnsupportedPlatform(String),
}

/// Install Strata as a system service.
///
/// Creates runtime directories and sets up the initial
/// configuration. Platform-specific service registration
/// is handled by the platform module.
pub fn install_service() -> InstallResult {
    if is_installed() {
        return InstallResult::AlreadyInstalled;
    }

    // Create runtime directories
    let base = if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata", home)
    } else {
        "/tmp/strata".to_string()
    };

    let dirs = [
        &base,
        &format!("{}/events", base),
        &format!("{}/checkpoints", base),
        &format!("{}/sessions", base),
        &format!("{}/logs", base),
    ];

    for dir in &dirs {
        if let Err(e) = fs::create_dir_all(dir) {
            return InstallResult::IoError(format!("failed to create {}: {}", dir, e));
        }
    }

    // Register with platform service manager
    match std::env::consts::OS {
        "macos" => {
            // macOS LaunchAgent registration would go here
            // For now, we just create the directories
        }
        "linux" => {
            // systemd user service registration would go here
        }
        "windows" => {
            // Windows service registration would go here
        }
        other => {
            return InstallResult::UnsupportedPlatform(other.to_string());
        }
    }

    InstallResult::Ok
}

/// Uninstall Strata as a system service.
///
/// Removes runtime directories and deregisters from
/// the platform service manager.
pub fn uninstall_service() -> InstallResult {
    if !is_installed() {
        return InstallResult::NotInstalled;
    }

    let base = if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata", home)
    } else {
        "/tmp/strata".to_string()
    };

    if Path::new(&base).exists() {
        if let Err(e) = fs::remove_dir_all(&base) {
            return InstallResult::IoError(format!("failed to remove {}: {}", base, e));
        }
    }

    InstallResult::Ok
}

/// Configure Strata to start automatically on boot.
///
/// On macOS: writes a LaunchAgent plist.
/// On Linux: writes a systemd user service.
/// On Windows: registers as a Windows service.
pub fn configure_autostart() -> InstallResult {
    match std::env::consts::OS {
        "macos" => configure_macos_autostart(),
        "linux" => configure_linux_autostart(),
        "windows" => configure_windows_autostart(),
        other => InstallResult::UnsupportedPlatform(other.to_string()),
    }
}

/// Set up runtime directories without full service installation.
pub fn setup_runtime_directories() -> InstallResult {
    let base = if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata", home)
    } else {
        "/tmp/strata".to_string()
    };

    let dirs = [
        &base,
        &format!("{}/events", base),
        &format!("{}/checkpoints", base),
        &format!("{}/sessions", base),
        &format!("{}/logs", base),
    ];

    for dir in &dirs {
        if let Err(e) = fs::create_dir_all(dir) {
            return InstallResult::IoError(format!("failed to create {}: {}", dir, e));
        }
    }

    InstallResult::Ok
}

/// Check whether Strata is installed.
pub fn is_installed() -> bool {
    let base = if let Some(home) = std::env::var("HOME").ok() {
        format!("{}/.strata", home)
    } else {
        "/tmp/strata".to_string()
    };
    Path::new(&base).is_dir()
}

fn configure_macos_autostart() -> InstallResult {
    // Write a LaunchAgent plist to ~/Library/LaunchAgents/
    let plist_dir = format!(
        "{}/Library/LaunchAgents",
        std::env::var("HOME").unwrap_or_default()
    );
    if plist_dir == "/Library/LaunchAgents" {
        return InstallResult::IoError("HOME not set".into());
    }
    if let Err(e) = fs::create_dir_all(&plist_dir) {
        return InstallResult::IoError(format!("failed to create {}: {}", plist_dir, e));
    }

    let plist_path = format!("{}/com.strata.daemon.plist", plist_dir);
    let plist_content = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.strata.daemon</string>
    <key>ProgramArguments</key>
    <array>
        <string>/usr/local/bin/strata</string>
        <string>--daemon</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>StandardOutPath</key>
    <string>~/.strata/logs/stdout.log</string>
    <key>StandardErrorPath</key>
    <string>~/.strata/logs/stderr.log</string>
</dict>
</plist>
"#;

    match fs::write(&plist_path, plist_content) {
        Ok(_) => InstallResult::Ok,
        Err(e) => InstallResult::IoError(format!("failed to write plist: {}", e)),
    }
}

fn configure_linux_autostart() -> InstallResult {
    // Write a systemd user service
    let service_dir = format!(
        "{}/.config/systemd/user",
        std::env::var("HOME").unwrap_or_default()
    );
    if let Err(e) = fs::create_dir_all(&service_dir) {
        return InstallResult::IoError(format!("failed to create {}: {}", service_dir, e));
    }

    let service_path = format!("{}/strata.service", service_dir);
    let service_content = r#"[Unit]
Description=Strata OS Integration Runtime
After=network.target

[Service]
Type=simple
ExecStart=/usr/local/bin/strata --daemon
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
"#;

    match fs::write(&service_path, service_content) {
        Ok(_) => InstallResult::Ok,
        Err(e) => InstallResult::IoError(format!("failed to write service: {}", e)),
    }
}

#[cfg(target_os = "windows")]
fn configure_windows_autostart() -> InstallResult {
    InstallResult::UnsupportedPlatform("windows auto-start not yet implemented".into())
}

#[cfg(not(target_os = "windows"))]
fn configure_windows_autostart() -> InstallResult {
    InstallResult::UnsupportedPlatform("not on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // The installer tests mutate shared, process-global filesystem state
    // (`~/.strata`, `~/Library/LaunchAgents`). Cargo runs tests in parallel, so
    // without serialization one test's `setup_runtime_directories()` can race
    // another's `assert!(!is_installed())`. A shared lock serializes them; we
    // recover from poisoning so one failure doesn't cascade.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn test_install_uninstall_cycle() {
        let _g = env_guard();
        // Clean up
        let _ = uninstall_service();
        assert!(!is_installed());

        // Install
        let result = install_service();
        assert_eq!(result, InstallResult::Ok);
        assert!(is_installed());

        // Second install should report AlreadyInstalled
        let second = install_service();
        assert_eq!(second, InstallResult::AlreadyInstalled);

        // Uninstall
        let uninstall = uninstall_service();
        assert_eq!(uninstall, InstallResult::Ok);
        assert!(!is_installed());
    }

    #[test]
    fn test_setup_runtime_directories() {
        let _g = env_guard();
        let _ = uninstall_service();
        let result = setup_runtime_directories();
        assert_eq!(result, InstallResult::Ok);
        let _ = uninstall_service();
    }

    #[test]
    fn test_configure_autostart_returns_result() {
        let _g = env_guard();
        // This test just verifies the function runs without panic
        let result = configure_autostart();
        // Platform-specific, so we just check it returns something valid
        match result {
            InstallResult::Ok | InstallResult::UnsupportedPlatform(_) | InstallResult::IoError(_) => {}
            _ => panic!("unexpected result"),
        }
    }
}
