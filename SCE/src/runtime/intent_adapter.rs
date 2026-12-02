//! # IntentAdapter — Phase K
//!
//! Convert RuntimeEvent → ControlIntent (ONLY transformation layer).
//!
//! ## Rules
//!
//! - NO planning logic allowed
//! - NO decomposition allowed
//! - NO capability inference beyond direct mapping
//! - If ambiguous → return None (do NOT guess)

use crate::platform::control::intent::ControlIntent;
use crate::runtime::{RuntimeEvent, SystemSignal};

/// Result of converting a RuntimeEvent to a ControlIntent.
#[derive(Debug)]
pub enum IntentConversion {
    /// A single, unambiguous ControlIntent was produced.
    Ready(ControlIntent),
    /// The event requires a response but is not a tool execution.
    /// This includes system signals and informational events.
    Informational(String),
    /// The event could not be converted (ambiguous or unsupported).
    None(String),
}

/// Convert a RuntimeEvent into a ControlIntent.
///
/// Only handles direct, unambiguous mappings.
/// If the input cannot be cleanly mapped, returns None.
pub fn convert_to_intent(event: &RuntimeEvent) -> IntentConversion {
    match event {
        RuntimeEvent::CliCommand { input, .. } => convert_cli_command(input),
        RuntimeEvent::UiAction { action, params, .. } => convert_ui_action(action, params),
        RuntimeEvent::MessageInput { text, .. } => convert_message_text(text),
        RuntimeEvent::ApiRequest { method, path, body, .. } => {
            convert_api_request(method, path, body)
        }
        RuntimeEvent::SystemSignal(signal) => convert_system_signal(signal),
    }
}

/// Returns true when the input maps to a deterministic kernel intent
/// (a recognized command or an informational command such as `help`/`exit`).
///
/// Used by the GUI to decide whether to keep a request on the deterministic
/// pipeline or hand it to an external (non-deterministic) model provider.
pub fn is_recognized_command(input: &str) -> bool {
    matches!(
        convert_cli_command(input),
        IntentConversion::Ready(_) | IntentConversion::Informational(_)
    )
}

fn convert_cli_command(input: &str) -> IntentConversion {
    let trimmed = input.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.is_empty() {
        return IntentConversion::None("empty input".into());
    }

    let cmd = parts[0].to_lowercase();
    let args = &parts[1..];

    match cmd.as_str() {
        "cpu" | "cpu_usage" | "get_cpu_usage" => IntentConversion::Ready(ControlIntent::GetCPUUsage),
        "memory" | "memory_pressure" | "get_memory_pressure" => {
            IntentConversion::Ready(ControlIntent::GetMemoryPressure)
        }
        "battery" | "battery_health" | "get_battery_health" => {
            IntentConversion::Ready(ControlIntent::GetBatteryHealth)
        }
        "disk" | "storage" | "disk_space" | "get_storage_usage" => {
            IntentConversion::Ready(ControlIntent::GetStorageUsage)
        }
        "uptime" | "system_uptime" | "get_uptime" => {
            IntentConversion::Ready(ControlIntent::GetSystemUptime)
        }
        "health" | "disk_health" | "get_disk_health" => {
            IntentConversion::Ready(ControlIntent::GetDiskHealth)
        }
        "apps" | "installed_apps" | "list_apps" | "get_installed_apps" => {
            IntentConversion::Ready(ControlIntent::GetInstalledApplicationsInventory)
        }
        "read" | "cat" => {
            if args.is_empty() {
                return IntentConversion::None("read requires a file path".into());
            }
            IntentConversion::Ready(ControlIntent::FileRead {
                path: args.join(" "),
            })
        }
        "write" => {
            if args.len() < 2 {
                return IntentConversion::None("write requires path and content".into());
            }
            let path = args[0].to_string();
            let content = args[1..].join(" ");
            IntentConversion::Ready(ControlIntent::FileWrite { path, content })
        }
        "ls" | "list" | "dir" | "list_dir" => {
            let path = if !args.is_empty() {
                args.join(" ")
            } else {
                ".".to_string()
            };
            IntentConversion::Ready(ControlIntent::FileListDirectory { path })
        }
        "mkdir" | "create_dir" => {
            if args.is_empty() {
                return IntentConversion::None("mkdir requires a path".into());
            }
            IntentConversion::Ready(ControlIntent::FileCreateDirectory {
                path: args.join(" "),
            })
        }
        "mv" | "move" | "rename" => {
            if args.len() < 2 {
                return IntentConversion::None("move requires source and destination".into());
            }
            IntentConversion::Ready(ControlIntent::FileMove {
                source: args[0].to_string(),
                destination: args[1].to_string(),
            })
        }
        "rm" | "delete" | "remove" => {
            if args.is_empty() {
                return IntentConversion::None("delete requires a path".into());
            }
            IntentConversion::Ready(ControlIntent::FileDelete {
                path: args.join(" "),
            })
        }
        "launch" | "open" => {
            if args.is_empty() {
                return IntentConversion::None("launch requires a bundle ID".into());
            }
            IntentConversion::Ready(ControlIntent::LaunchApplication {
                bundle_id: args[0].to_string(),
                args: vec![],
            })
        }
        "quit" | "stop" => {
            if args.is_empty() {
                return IntentConversion::None("quit requires a bundle ID".into());
            }
            IntentConversion::Ready(ControlIntent::QuitApplication {
                bundle_id: args[0].to_string(),
            })
        }
        "running" | "ps" | "running_apps" | "list_running" => {
            IntentConversion::Ready(ControlIntent::ListRunningApplications)
        }
        "check_app" | "installed" => {
            if args.is_empty() {
                return IntentConversion::None("check_app requires a bundle ID".into());
            }
            IntentConversion::Ready(ControlIntent::CheckApplicationInstalled {
                bundle_id: args[0].to_string(),
            })
        }
        "help" | "commands" => IntentConversion::Informational(
            "Available commands: cpu, memory, battery, disk, uptime, health, apps, read <path>, write <path> <content>, ls [path], mkdir <path>, mv <src> <dst>, rm <path>, launch <bundle_id>, quit <bundle_id>, running, check_app <bundle_id>, help, exit".into(),
        ),
        "exit" | "quit_session" => IntentConversion::Informational("exit".into()),
        _ => IntentConversion::None(format!("unrecognized command: {}", cmd)),
    }
}

fn convert_ui_action(action: &str, params: &[(String, String)]) -> IntentConversion {
    match action {
        "get_cpu_usage" => IntentConversion::Ready(ControlIntent::GetCPUUsage),
        "get_memory_pressure" => IntentConversion::Ready(ControlIntent::GetMemoryPressure),
        "get_battery_health" => IntentConversion::Ready(ControlIntent::GetBatteryHealth),
        "get_storage_usage" => IntentConversion::Ready(ControlIntent::GetStorageUsage),
        "get_system_uptime" => IntentConversion::Ready(ControlIntent::GetSystemUptime),
        "get_disk_health" => IntentConversion::Ready(ControlIntent::GetDiskHealth),
        "get_installed_apps" => {
            IntentConversion::Ready(ControlIntent::GetInstalledApplicationsInventory)
        }
        "list_running" => IntentConversion::Ready(ControlIntent::ListRunningApplications),
        "read_file" => {
            let path = params.iter().find(|(k, _)| k == "path").map(|(_, v)| v.clone());
            match path {
                Some(p) => IntentConversion::Ready(ControlIntent::FileRead { path: p }),
                None => IntentConversion::None("read_file requires 'path' parameter".into()),
            }
        }
        "write_file" => {
            let path = params.iter().find(|(k, _)| k == "path").map(|(_, v)| v.clone());
            let content = params.iter().find(|(k, _)| k == "content").map(|(_, v)| v.clone());
            match (path, content) {
                (Some(p), Some(c)) => {
                    IntentConversion::Ready(ControlIntent::FileWrite { path: p, content: c })
                }
                _ => IntentConversion::None("write_file requires 'path' and 'content' parameters".into()),
            }
        }
        _ => IntentConversion::None(format!("unrecognized UI action: {}", action)),
    }
}

fn convert_message_text(text: &str) -> IntentConversion {
    // Messages are treated the same as CLI input for deterministic mapping.
    convert_cli_command(text)
}

fn convert_api_request(method: &str, path: &str, _body: &str) -> IntentConversion {
    match (method, path) {
        ("GET", "/cpu") => IntentConversion::Ready(ControlIntent::GetCPUUsage),
        ("GET", "/memory") => IntentConversion::Ready(ControlIntent::GetMemoryPressure),
        ("GET", "/battery") => IntentConversion::Ready(ControlIntent::GetBatteryHealth),
        ("GET", "/storage") => IntentConversion::Ready(ControlIntent::GetStorageUsage),
        ("GET", "/uptime") => IntentConversion::Ready(ControlIntent::GetSystemUptime),
        ("GET", "/disk") => IntentConversion::Ready(ControlIntent::GetDiskHealth),
        ("GET", "/apps") => IntentConversion::Ready(ControlIntent::GetInstalledApplicationsInventory),
        ("GET", "/running") => IntentConversion::Ready(ControlIntent::ListRunningApplications),
        ("GET", "/health") => IntentConversion::Informational("system is running".into()),
        _ => IntentConversion::None(format!("unrecognized API request: {} {}", method, path)),
    }
}

fn convert_system_signal(signal: &SystemSignal) -> IntentConversion {
    match signal {
        SystemSignal::Heartbeat => IntentConversion::Informational("heartbeat".into()),
        SystemSignal::Shutdown => IntentConversion::Informational("shutdown".into()),
        SystemSignal::Reload => IntentConversion::Informational("reload".into()),
        SystemSignal::Gc => IntentConversion::Informational("gc".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_commands_are_deterministic() {
        for cmd in ["cpu", "memory", "battery", "disk", "uptime", "help", "exit", "read a.txt"] {
            assert!(is_recognized_command(cmd), "expected recognized: {}", cmd);
        }
    }

    #[test]
    fn unrecognized_natural_language_is_not_deterministic() {
        for text in ["xyznonexistent99999", "Check system status", "what apps are open?"] {
            assert!(!is_recognized_command(text), "expected unrecognized: {}", text);
        }
    }

    #[test]
    fn test_cli_cpu() {
        match convert_cli_command("cpu") {
            IntentConversion::Ready(ControlIntent::GetCPUUsage) => {}
            _ => panic!("expected GetCPUUsage"),
        }
    }

    #[test]
    fn test_cli_memory() {
        match convert_cli_command("memory") {
            IntentConversion::Ready(ControlIntent::GetMemoryPressure) => {}
            _ => panic!("expected GetMemoryPressure"),
        }
    }

    #[test]
    fn test_cli_read_file() {
        match convert_cli_command("read /etc/hosts") {
            IntentConversion::Ready(ControlIntent::FileRead { path }) => {
                assert_eq!(path, "/etc/hosts");
            }
            _ => panic!("expected FileRead"),
        }
    }

    #[test]
    fn test_cli_read_missing_path() {
        match convert_cli_command("read") {
            IntentConversion::None(msg) => assert!(msg.contains("requires")),
            _ => panic!("expected None"),
        }
    }

    #[test]
    fn test_cli_write_file() {
        match convert_cli_command("write /tmp/test.txt hello world") {
            IntentConversion::Ready(ControlIntent::FileWrite { path, content }) => {
                assert_eq!(path, "/tmp/test.txt");
                assert_eq!(content, "hello world");
            }
            _ => panic!("expected FileWrite"),
        }
    }

    #[test]
    fn test_cli_list_dir() {
        match convert_cli_command("ls /tmp") {
            IntentConversion::Ready(ControlIntent::FileListDirectory { path }) => {
                assert_eq!(path, "/tmp");
            }
            _ => panic!("expected FileListDirectory"),
        }
    }

    #[test]
    fn test_cli_list_dir_default() {
        match convert_cli_command("ls") {
            IntentConversion::Ready(ControlIntent::FileListDirectory { path }) => {
                assert_eq!(path, ".");
            }
            _ => panic!("expected FileListDirectory"),
        }
    }

    #[test]
    fn test_cli_mkdir() {
        match convert_cli_command("mkdir /tmp/newdir") {
            IntentConversion::Ready(ControlIntent::FileCreateDirectory { path }) => {
                assert_eq!(path, "/tmp/newdir");
            }
            _ => panic!("expected FileCreateDirectory"),
        }
    }

    #[test]
    fn test_cli_move_file() {
        match convert_cli_command("mv /tmp/a /tmp/b") {
            IntentConversion::Ready(ControlIntent::FileMove { source, destination }) => {
                assert_eq!(source, "/tmp/a");
                assert_eq!(destination, "/tmp/b");
            }
            _ => panic!("expected FileMove"),
        }
    }

    #[test]
    fn test_cli_delete_file() {
        match convert_cli_command("rm /tmp/test.txt") {
            IntentConversion::Ready(ControlIntent::FileDelete { path }) => {
                assert_eq!(path, "/tmp/test.txt");
            }
            _ => panic!("expected FileDelete"),
        }
    }

    #[test]
    fn test_cli_launch_app() {
        match convert_cli_command("launch com.apple.Safari") {
            IntentConversion::Ready(ControlIntent::LaunchApplication { bundle_id, .. }) => {
                assert_eq!(bundle_id, "com.apple.Safari");
            }
            _ => panic!("expected LaunchApplication"),
        }
    }

    #[test]
    fn test_cli_help() {
        match convert_cli_command("help") {
            IntentConversion::Informational(msg) => assert!(msg.contains("cpu")),
            _ => panic!("expected Informational"),
        }
    }

    #[test]
    fn test_cli_unrecognized() {
        match convert_cli_command("xyzzy plugh") {
            IntentConversion::None(msg) => assert!(msg.contains("unrecognized")),
            _ => panic!("expected None"),
        }
    }

    #[test]
    fn test_event_to_intent_cli() {
        let id = crate::runtime::SessionId("test".into());
        let event = RuntimeEvent::CliCommand {
            user_id: "test_user".into(),
            input: "cpu".into(),
            session: id,
        };
        match convert_to_intent(&event) {
            IntentConversion::Ready(ControlIntent::GetCPUUsage) => {}
            _ => panic!("expected GetCPUUsage"),
        }
    }

    #[test]
    fn test_system_signal_heartbeat() {
        let event = RuntimeEvent::SystemSignal(SystemSignal::Heartbeat);
        match convert_to_intent(&event) {
            IntentConversion::Informational(msg) => assert_eq!(msg, "heartbeat"),
            _ => panic!("expected Informational"),
        }
    }

    #[test]
    fn test_ui_action_cpu() {
        match convert_ui_action("get_cpu_usage", &[]) {
            IntentConversion::Ready(ControlIntent::GetCPUUsage) => {}
            _ => panic!("expected GetCPUUsage"),
        }
    }

    #[test]
    fn test_ui_action_read_file() {
        let params = vec![("path".into(), "/tmp/test.txt".into())];
        match convert_ui_action("read_file", &params) {
            IntentConversion::Ready(ControlIntent::FileRead { path }) => {
                assert_eq!(path, "/tmp/test.txt");
            }
            _ => panic!("expected FileRead"),
        }
    }

    #[test]
    fn test_ui_action_missing_params() {
        match convert_ui_action("read_file", &[]) {
            IntentConversion::None(msg) => assert!(msg.contains("requires")),
            _ => panic!("expected None"),
        }
    }

    #[test]
    fn test_api_get_cpu() {
        match convert_api_request("GET", "/cpu", "") {
            IntentConversion::Ready(ControlIntent::GetCPUUsage) => {}
            _ => panic!("expected GetCPUUsage"),
        }
    }

    #[test]
    fn test_api_unrecognized() {
        match convert_api_request("POST", "/unknown", "{}") {
            IntentConversion::None(msg) => assert!(msg.contains("unrecognized")),
            _ => panic!("expected None"),
        }
    }

    #[test]
    fn test_message_text() {
        match convert_message_text("battery") {
            IntentConversion::Ready(ControlIntent::GetBatteryHealth) => {}
            _ => panic!("expected GetBatteryHealth"),
        }
    }

    #[test]
    fn test_empty_input() {
        match convert_cli_command("") {
            IntentConversion::None(msg) => assert!(msg.contains("empty")),
            _ => panic!("expected None"),
        }
    }
}
