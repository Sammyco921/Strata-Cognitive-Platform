//! # Linux systemd — Phase L
//!
//! Linux-specific systemd service integration (stub).

/// Register Strata as a systemd user service.
pub fn register_systemd_service() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let service_dir = format!("{}/.config/systemd/user", home);
    std::fs::create_dir_all(&service_dir)
        .map_err(|e| format!("failed to create systemd dir: {}", e))?;

    let service_path = format!("{}/strata.service", service_dir);
    let content = r#"[Unit]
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

    std::fs::write(&service_path, content)
        .map_err(|e| format!("failed to write service file: {}", e))?;

    Ok(service_path)
}

/// Unregister the systemd service.
pub fn unregister_systemd_service() -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let service_path = format!("{}/.config/systemd/user/strata.service", home);

    if std::path::Path::new(&service_path).exists() {
        std::fs::remove_file(&service_path)
            .map_err(|e| format!("failed to remove service: {}", e))?;
    }

    Ok(())
}

/// Check if the systemd service is registered.
pub fn is_systemd_service_registered() -> bool {
    let home = match std::env::var("HOME") {
        Ok(h) => h,
        Err(_) => return false,
    };
    let path = format!("{}/.config/systemd/user/strata.service", home);
    std::path::Path::new(&path).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_unregister() {
        let _ = unregister_systemd_service();
        assert!(!is_systemd_service_registered());

        let result = register_systemd_service();
        // On non-Linux, HOME may not have ~/.config, but the function
        // should still create the directory
        assert!(result.is_ok());

        let _ = unregister_systemd_service();
    }
}
