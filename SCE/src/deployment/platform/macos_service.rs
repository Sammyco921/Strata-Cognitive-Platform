//! # macOS Service — Phase L
//!
//! macOS-specific service integration via LaunchAgent.

/// Register Strata as a macOS LaunchAgent.
///
/// This creates a plist in ~/Library/LaunchAgents that
/// launches Strata at user login.
pub fn register_launch_agent() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let plist_path = format!("{}/Library/LaunchAgents/com.strata.daemon.plist", home);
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

    std::fs::write(&plist_path, plist_content)
        .map_err(|e| format!("failed to write plist: {}", e))?;

    Ok(plist_path)
}

/// Unregister the macOS LaunchAgent.
pub fn unregister_launch_agent() -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let plist_path = format!("{}/Library/LaunchAgents/com.strata.daemon.plist", home);

    if std::path::Path::new(&plist_path).exists() {
        std::fs::remove_file(&plist_path)
            .map_err(|e| format!("failed to remove plist: {}", e))?;
    }

    Ok(())
}

/// Check if the LaunchAgent is registered.
pub fn is_launch_agent_registered() -> bool {
    let home = match std::env::var("HOME") {
        Ok(h) => h,
        Err(_) => return false,
    };
    let plist_path = format!("{}/Library/LaunchAgents/com.strata.daemon.plist", home);
    std::path::Path::new(&plist_path).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_unregister() {
        // Clean up first
        let _ = unregister_launch_agent();
        assert!(!is_launch_agent_registered());

        // Register
        let result = register_launch_agent();
        assert!(result.is_ok());
        assert!(is_launch_agent_registered());

        // Unregister
        let unreg = unregister_launch_agent();
        assert!(unreg.is_ok());
        assert!(!is_launch_agent_registered());
    }
}
