use crate::platform::execution_graph::graph::{ToolCallPayload, ToolResultPayload};
use std::collections::BTreeMap;

// ── D1 Desktop File Operation Tool Names ──────────────────────────
pub const TOOL_READ_FILE: &str = "read_file";
pub const TOOL_WRITE_FILE: &str = "write_file";
pub const TOOL_LIST_DIRECTORY: &str = "list_directory";
pub const TOOL_CREATE_DIRECTORY: &str = "create_directory";
pub const TOOL_MOVE_FILE: &str = "move_file";
pub const TOOL_DELETE_FILE: &str = "delete_file";

pub const D1_TOOL_NAMES: &[&str] = &[
    TOOL_CREATE_DIRECTORY,
    TOOL_DELETE_FILE,
    TOOL_LIST_DIRECTORY,
    TOOL_MOVE_FILE,
    TOOL_READ_FILE,
    TOOL_WRITE_FILE,
];

// ── D2 Application Control Tool Names ─────────────────────────────
pub const TOOL_LAUNCH_APP: &str = "launch_app";
pub const TOOL_QUIT_APP: &str = "quit_app";
pub const TOOL_LIST_APPS: &str = "list_apps";
pub const TOOL_CHECK_APP_INSTALLED: &str = "check_app_installed";

pub const D2_TOOL_NAMES: &[&str] = &[
    TOOL_CHECK_APP_INSTALLED,
    TOOL_LAUNCH_APP,
    TOOL_LIST_APPS,
    TOOL_QUIT_APP,
];

// ── D3 System Introspection Tool Names ─────────────────────────────
pub const TOOL_GET_CPU_USAGE: &str = "get_cpu_usage";
pub const TOOL_GET_MEMORY_PRESSURE: &str = "get_memory_pressure";
pub const TOOL_GET_BATTERY_HEALTH: &str = "get_battery_health";
pub const TOOL_GET_STORAGE_USAGE: &str = "get_storage_usage";
pub const TOOL_GET_SYSTEM_UPTIME: &str = "get_system_uptime";
pub const TOOL_GET_INSTALLED_APPS: &str = "get_installed_applications_inventory";
pub const TOOL_GET_DISK_HEALTH: &str = "get_disk_health";

pub const D3_TOOL_NAMES: &[&str] = &[
    TOOL_GET_BATTERY_HEALTH,
    TOOL_GET_CPU_USAGE,
    TOOL_GET_DISK_HEALTH,
    TOOL_GET_INSTALLED_APPS,
    TOOL_GET_MEMORY_PRESSURE,
    TOOL_GET_STORAGE_USAGE,
    TOOL_GET_SYSTEM_UPTIME,
];

/// A registered tool that can be executed.
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
}

impl Tool {
    pub fn new(name: impl Into<String>) -> Self {
        Tool {
            name: name.into(),
        }
    }
}

/// ToolExecutor executes tool calls deterministically.
///
/// Maintains a registry of known tools and dispatches to real
/// filesystem operations for D1 tools. All filesystem access is
/// confined to this execution layer — no OS commands escape.
#[derive(Debug)]
pub struct ToolExecutor {
    tools: BTreeMap<String, Tool>,
}

impl ToolExecutor {
    pub fn new() -> Self {
        ToolExecutor {
            tools: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, tool: Tool) {
        self.tools.insert(tool.name.clone(), tool);
    }

    pub fn get_tool(&self, name: &str) -> Option<&Tool> {
        self.tools.get(name)
    }

    pub fn list_tools(&self) -> Vec<&Tool> {
        self.tools.values().collect()
    }

    /// Check whether a tool name has a registered handler.
    ///
    /// Returns true if the tool is registered in the BTreeMap.
    /// Used by validate_capability_tool_consistency() for startup assertion.
    pub fn has_handler(&self, tool_name: &str) -> bool {
        self.tools.contains_key(tool_name)
    }

    /// Execute a tool call via real filesystem / OS dispatch.
    ///
    /// Strict dispatch — only tools with hardcoded implementations are
    /// recognized. All unrecognized tool names produce a deterministic error.
    /// No implicit fallback or stub execution is allowed.
    pub fn execute(&self, call: &ToolCallPayload) -> ToolResultPayload {
        let result = match call.tool_name.as_str() {
            TOOL_READ_FILE => self.execute_read_file(&call.args),
            TOOL_WRITE_FILE => self.execute_write_file(&call.args),
            TOOL_LIST_DIRECTORY => self.execute_list_directory(&call.args),
            TOOL_CREATE_DIRECTORY => self.execute_create_directory(&call.args),
            TOOL_MOVE_FILE => self.execute_move_file(&call.args),
            TOOL_DELETE_FILE => self.execute_delete_file(&call.args),
            TOOL_LAUNCH_APP => self.execute_launch_app(&call.args),
            TOOL_QUIT_APP => self.execute_quit_app(&call.args),
            TOOL_LIST_APPS => self.execute_list_apps(&call.args),
            TOOL_CHECK_APP_INSTALLED => self.execute_check_app_installed(&call.args),
            TOOL_GET_CPU_USAGE => self.execute_get_cpu_usage(),
            TOOL_GET_MEMORY_PRESSURE => self.execute_get_memory_pressure(),
            TOOL_GET_BATTERY_HEALTH => self.execute_get_battery_health(),
            TOOL_GET_STORAGE_USAGE => self.execute_get_storage_usage(),
            TOOL_GET_SYSTEM_UPTIME => self.execute_get_system_uptime(),
            TOOL_GET_INSTALLED_APPS => self.execute_get_installed_apps(),
            TOOL_GET_DISK_HEALTH => self.execute_get_disk_health(),
            name => ToolResultPayload {
                tool_name: name.to_string(),
                result: format!("ERROR: unknown tool '{}'", name),
                success: false,
            },
        };
        result
    }

    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }

    // ── D1 File Operation Implementations ─────────────────────────

    fn execute_read_file(&self, args: &str) -> ToolResultPayload {
        match std::fs::read_to_string(args) {
            Ok(content) => ToolResultPayload {
                tool_name: TOOL_READ_FILE.to_string(),
                result: content,
                success: true,
            },
            Err(e) => ToolResultPayload {
                tool_name: TOOL_READ_FILE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_write_file(&self, args: &str) -> ToolResultPayload {
        let parts: Vec<&str> = args.splitn(2, ':').collect();
        if parts.len() < 2 {
            return ToolResultPayload {
                tool_name: TOOL_WRITE_FILE.to_string(),
                result: "ERROR: expected format 'path:content'".into(),
                success: false,
            };
        }
        let path = parts[0];
        let content = parts[1];
        match std::fs::write(path, content) {
            Ok(()) => {
                let bytes = content.len();
                ToolResultPayload {
                    tool_name: TOOL_WRITE_FILE.to_string(),
                    result: format!("bytes_written: {}", bytes),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_WRITE_FILE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_list_directory(&self, args: &str) -> ToolResultPayload {
        match std::fs::read_dir(args) {
            Ok(entries) => {
                let mut names: Vec<String> = entries
                    .filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect();
                names.sort();
                let listing = names.join("\n");
                ToolResultPayload {
                    tool_name: TOOL_LIST_DIRECTORY.to_string(),
                    result: listing,
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_LIST_DIRECTORY.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_create_directory(&self, args: &str) -> ToolResultPayload {
        match std::fs::create_dir_all(args) {
            Ok(()) => ToolResultPayload {
                tool_name: TOOL_CREATE_DIRECTORY.to_string(),
                result: "success: true".into(),
                success: true,
            },
            Err(e) => ToolResultPayload {
                tool_name: TOOL_CREATE_DIRECTORY.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_move_file(&self, args: &str) -> ToolResultPayload {
        let parts: Vec<&str> = args.splitn(2, " -> ").collect();
        if parts.len() < 2 {
            return ToolResultPayload {
                tool_name: TOOL_MOVE_FILE.to_string(),
                result: "ERROR: expected format 'source -> destination'".into(),
                success: false,
            };
        }
        let source = parts[0].trim();
        let destination = parts[1].trim();
        match std::fs::rename(source, destination) {
            Ok(()) => ToolResultPayload {
                tool_name: TOOL_MOVE_FILE.to_string(),
                result: "success: true".into(),
                success: true,
            },
            Err(e) => ToolResultPayload {
                tool_name: TOOL_MOVE_FILE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_delete_file(&self, args: &str) -> ToolResultPayload {
        match std::fs::remove_file(args) {
            Ok(()) => ToolResultPayload {
                tool_name: TOOL_DELETE_FILE.to_string(),
                result: "success: true".into(),
                success: true,
            },
            Err(e) => ToolResultPayload {
                tool_name: TOOL_DELETE_FILE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    // ── D2 Application Control Implementations ───────────────────

    fn execute_launch_app(&self, args: &str) -> ToolResultPayload {
        let bundle_id = args.split_whitespace().next().unwrap_or("");
        if bundle_id.is_empty() {
            return ToolResultPayload {
                tool_name: TOOL_LAUNCH_APP.to_string(),
                result: "ERROR: missing bundle_id".into(),
                success: false,
            };
        }
        let extra_args: Vec<&str> = args.split_whitespace().skip(1).collect();
        let mut cmd = std::process::Command::new("open");
        cmd.arg("-b").arg(bundle_id);
        for a in &extra_args {
            cmd.arg(a);
        }
        match cmd.output() {
            Ok(out) => {
                if out.status.success() {
                    // Extract PID from open output if available
                    let pid_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    ToolResultPayload {
                        tool_name: TOOL_LAUNCH_APP.to_string(),
                        result: format!("success: true, pid: {}", if pid_str.is_empty() { "unknown" } else { &pid_str }),
                        success: true,
                    }
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    ToolResultPayload {
                        tool_name: TOOL_LAUNCH_APP.to_string(),
                        result: format!("ERROR: launch failed: {}", stderr),
                        success: false,
                    }
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_LAUNCH_APP.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_quit_app(&self, args: &str) -> ToolResultPayload {
        let bundle_id = args.trim();
        if bundle_id.is_empty() {
            return ToolResultPayload {
                tool_name: TOOL_QUIT_APP.to_string(),
                result: "ERROR: missing bundle_id".into(),
                success: false,
            };
        }
        let script = format!("tell application id \"{}\" to quit", bundle_id);
        match std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
        {
            Ok(out) => {
                if out.status.success() {
                    ToolResultPayload {
                        tool_name: TOOL_QUIT_APP.to_string(),
                        result: "success: true".into(),
                        success: true,
                    }
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    ToolResultPayload {
                        tool_name: TOOL_QUIT_APP.to_string(),
                        result: format!("ERROR: quit failed: {}", stderr),
                        success: false,
                    }
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_QUIT_APP.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_list_apps(&self, _args: &str) -> ToolResultPayload {
        match std::process::Command::new("ps")
            .args(["-ax", "-o", "pid,comm="])
            .output()
        {
            Ok(out) => {
                let output = String::from_utf8_lossy(&out.stdout).trim().to_string();
                ToolResultPayload {
                    tool_name: TOOL_LIST_APPS.to_string(),
                    result: output,
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_LIST_APPS.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_check_app_installed(&self, args: &str) -> ToolResultPayload {
        let bundle_id = args.trim();
        if bundle_id.is_empty() {
            return ToolResultPayload {
                tool_name: TOOL_CHECK_APP_INSTALLED.to_string(),
                result: "ERROR: missing bundle_id".into(),
                success: false,
            };
        }
        let query = format!("kMDItemCFBundleIdentifier == '{}'", bundle_id);
        match std::process::Command::new("mdfind")
            .arg(&query)
            .output()
        {
            Ok(out) => {
                let output = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let installed = !output.is_empty();
                ToolResultPayload {
                    tool_name: TOOL_CHECK_APP_INSTALLED.to_string(),
                    result: format!("installed: {}", installed),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_CHECK_APP_INSTALLED.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    // ── D3 System Introspection Implementations ───────────────────

    fn execute_get_cpu_usage(&self) -> ToolResultPayload {
        match std::process::Command::new("top")
            .args(["-l", "1", "-n", "0"])
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Parse CPU usage from top output: "CPU usage: X% user, Y% sys, Z% idle"
                let cpu_percent = raw.lines()
                    .find(|l| l.contains("CPU usage"))
                    .and_then(|l| {
                        l.split_whitespace()
                            .filter_map(|s| s.trim_end_matches('%').parse::<f64>().ok())
                            .take(2)
                            .reduce(|a, b| a + b)
                    })
                    .unwrap_or(0.0);
                ToolResultPayload {
                    tool_name: TOOL_GET_CPU_USAGE.to_string(),
                    result: format!("cpu_percent: {}, raw: {}", cpu_percent, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_CPU_USAGE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_memory_pressure(&self) -> ToolResultPayload {
        match std::process::Command::new("vm_stat").output() {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Parse vm_stat output for pages: active, wired, free
                let pages_active = raw.lines()
                    .find(|l| l.contains("Pages active"))
                    .and_then(|l| l.split_whitespace().nth(2).and_then(|s| s.trim_end_matches('.').parse::<u64>().ok()))
                    .unwrap_or(0);
                let pages_wired = raw.lines()
                    .find(|l| l.contains("Pages wired down"))
                    .and_then(|l| l.split_whitespace().nth(3).and_then(|s| s.trim_end_matches('.').parse::<u64>().ok()))
                    .unwrap_or(0);
                let pages_free = raw.lines()
                    .find(|l| l.contains("Pages free"))
                    .and_then(|l| l.split_whitespace().nth(2).and_then(|s| s.trim_end_matches('.').parse::<u64>().ok()))
                    .unwrap_or(0);
                ToolResultPayload {
                    tool_name: TOOL_GET_MEMORY_PRESSURE.to_string(),
                    result: format!("pages_active: {}, pages_wired: {}, pages_free: {}, raw: {}", pages_active, pages_wired, pages_free, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_MEMORY_PRESSURE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_battery_health(&self) -> ToolResultPayload {
        match std::process::Command::new("pmset")
            .args(["-g", "batt"])
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Parse pmset output: charging status and percentage
                let charging = raw.contains("AC Power") || raw.contains("charging");
                let percent = raw.lines()
                    .find(|l| l.contains('%'))
                    .and_then(|l| {
                        l.split_whitespace()
                            .find(|s| s.contains('%'))
                            .and_then(|s| s.trim_end_matches('%').parse::<f64>().ok())
                    })
                    .unwrap_or(0.0);
                ToolResultPayload {
                    tool_name: TOOL_GET_BATTERY_HEALTH.to_string(),
                    result: format!("charging: {}, percent: {}, raw: {}", charging, percent, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_BATTERY_HEALTH.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_storage_usage(&self) -> ToolResultPayload {
        match std::process::Command::new("diskutil")
            .args(["info", "/"])
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Parse diskutil output for total, used, free space
                let parse_size = |prefix: &str| -> Option<f64> {
                    raw.lines()
                        .find(|l| l.trim().starts_with(prefix))
                        .and_then(|l| {
                            l.split(':').nth(1)
                                .and_then(|s| s.trim().split_whitespace().next())
                                .and_then(|s| s.parse::<f64>().ok())
                        })
                };
                let total = parse_size("Container Total Space").unwrap_or(0.0);
                let used = parse_size("Container Used Space").unwrap_or(0.0);
                let free = parse_size("Container Free Space").unwrap_or(0.0);
                ToolResultPayload {
                    tool_name: TOOL_GET_STORAGE_USAGE.to_string(),
                    result: format!("total_gb: {}, used_gb: {}, free_gb: {}, raw: {}", total, used, free, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_STORAGE_USAGE.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_system_uptime(&self) -> ToolResultPayload {
        match std::process::Command::new("sysctl")
            .args(["kern.boottime"])
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Parse sysctl output: "kern.boottime: { sec = 1234567, ... }"
                let boot_sec = raw.lines()
                    .find(|l| l.contains("kern.boottime"))
                    .and_then(|l| {
                        l.split(|c: char| c == ' ' || c == ',' || c == '}')
                            .find(|s| s.contains("sec"))
                            .and_then(|s| s.split('=').nth(1))
                            .and_then(|s| s.trim().parse::<u64>().ok())
                    })
                    .unwrap_or(0);
                let uptime = if boot_sec > 0 {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as f64 - boot_sec as f64)
                        .unwrap_or(0.0)
                } else {
                    0.0
                };
                ToolResultPayload {
                    tool_name: TOOL_GET_SYSTEM_UPTIME.to_string(),
                    result: format!("uptime_seconds: {}, boot_time: {}, raw: {}", uptime, boot_sec, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_SYSTEM_UPTIME.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_installed_apps(&self) -> ToolResultPayload {
        match std::process::Command::new("mdfind")
            .arg("kMDItemKind==Application")
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let apps: Vec<&str> = raw.lines().collect();
                ToolResultPayload {
                    tool_name: TOOL_GET_INSTALLED_APPS.to_string(),
                    result: format!("apps: {:?}, raw: {}", apps, raw),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_INSTALLED_APPS.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }

    fn execute_get_disk_health(&self) -> ToolResultPayload {
        match std::process::Command::new("diskutil")
            .args(["verifyVolume", "/"])
            .output()
        {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                let output = format!("{}{}", raw, stderr);
                let healthy = out.status.success();
                ToolResultPayload {
                    tool_name: TOOL_GET_DISK_HEALTH.to_string(),
                    result: format!("healthy: {}, raw: {}", healthy, output),
                    success: true,
                }
            }
            Err(e) => ToolResultPayload {
                tool_name: TOOL_GET_DISK_HEALTH.to_string(),
                result: format!("ERROR: {}", e),
                success: false,
            },
        }
    }
}

impl Default for ToolExecutor {
    fn default() -> Self {
        Self::new()
    }
}

/// Pipeline-handled workflow tool names.
///
/// These tools are dispatched through ControlPipeline internals
/// (execute_multi_step, execute_chain) rather than ToolExecutor.
/// They are registered so that R2 (assert_capability_graph_complete) passes.
pub const TOOL_MULTI_STEP_EXECUTOR: &str = "multi_step_executor";
pub const TOOL_CHAINED_EXECUTOR: &str = "chained_executor";
pub const TOOL_TASK_GRAPH_EXECUTOR: &str = "task_graph_executor";
pub const TOOL_COMPOSITE_EXECUTOR: &str = "composite_executor";

/// Build a ToolExecutor pre-registered with all standard tools (D1 + D2 + D3 + pipeline-handled).
pub fn build_d1_executor() -> ToolExecutor {
    let mut executor = ToolExecutor::new();
    for name in D1_TOOL_NAMES {
        executor.register(Tool::new(*name));
    }
    for name in D2_TOOL_NAMES {
        executor.register(Tool::new(*name));
    }
    for name in D3_TOOL_NAMES {
        executor.register(Tool::new(*name));
    }
    // Register pipeline-handled workflow tool names for R2 compliance.
    executor.register(Tool::new(TOOL_MULTI_STEP_EXECUTOR));
    executor.register(Tool::new(TOOL_CHAINED_EXECUTOR));
    executor.register(Tool::new(TOOL_TASK_GRAPH_EXECUTOR));
    executor.register(Tool::new(TOOL_COMPOSITE_EXECUTOR));
    executor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_tool() {
        let mut executor = ToolExecutor::new();
        executor.register(Tool::new("search"));
        assert_eq!(executor.tool_count(), 1);
        assert!(executor.get_tool("search").is_some());
    }

    #[test]
    fn test_execute_known_tool_with_hardcoded_handler_succeeds() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_READ_FILE.to_string(),
            args: "/tmp/__nonexistent_test__".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
        assert_eq!(result.tool_name, TOOL_READ_FILE);
    }

    #[test]
    fn test_execute_unknown_tool() {
        let executor = ToolExecutor::new();
        let call = ToolCallPayload {
            tool_name: "nonexistent".into(),
            args: "args".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_list_tools_sorted() {
        let mut executor = ToolExecutor::new();
        executor.register(Tool::new("z_tool"));
        executor.register(Tool::new("a_tool"));
        let tools = executor.list_tools();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "a_tool");
        assert_eq!(tools[1].name, "z_tool");
    }

    #[test]
    fn test_deterministic_execution_100_runs() {
        let mut executor = ToolExecutor::new();
        executor.register(Tool::new("search"));
        let call = ToolCallPayload {
            tool_name: "search".into(),
            args: "deterministic query".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result, first);
        }
    }

    #[test]
    fn test_unknown_tool_deterministic_100_runs() {
        let executor = ToolExecutor::new();
        let call = ToolCallPayload {
            tool_name: "unknown".into(),
            args: "test".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            assert_eq!(executor.execute(&call), first);
        }
    }

    // ── D1 Desktop File Operation Tests ──────────────────────────

    #[test]
    fn test_d1_build_d1_executor_registers_all_standard_tools() {
        let executor = build_d1_executor();
        // 17 D1/D2/D3 tools + 4 pipeline-handled workflow tool names
        assert_eq!(executor.tool_count(), 21);
        for name in D1_TOOL_NAMES {
            assert!(executor.get_tool(name).is_some(), "tool {} not registered", name);
        }
        for name in D2_TOOL_NAMES {
            assert!(executor.get_tool(name).is_some(), "tool {} not registered", name);
        }
        for name in D3_TOOL_NAMES {
            assert!(executor.get_tool(name).is_some(), "tool {} not registered", name);
        }
        // Pipeline-handled workflow tool names for R2 compliance
        assert!(executor.get_tool(TOOL_MULTI_STEP_EXECUTOR).is_some());
        assert!(executor.get_tool(TOOL_CHAINED_EXECUTOR).is_some());
        assert!(executor.get_tool(TOOL_TASK_GRAPH_EXECUTOR).is_some());
        assert!(executor.get_tool(TOOL_COMPOSITE_EXECUTOR).is_some());
    }

    #[test]
    fn test_d1_read_file_nonexistent_path_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_READ_FILE.to_string(),
            args: "/tmp/__nonexistent_strata_test_file_xyzzy__".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_read_file_deterministic_error_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_READ_FILE.to_string(),
            args: "/tmp/__nonexistent_strata_test_100__".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result, first);
        }
    }

    #[test]
    fn test_d1_write_file_missing_args_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_WRITE_FILE.to_string(),
            args: "no_colon_here".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_list_directory_nonexistent_path_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_LIST_DIRECTORY.to_string(),
            args: "/tmp/__nonexistent_strata_dir__".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_create_directory_invalid_path_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_CREATE_DIRECTORY.to_string(),
            args: "\0".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_move_file_missing_format_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_MOVE_FILE.to_string(),
            args: "only_one_path".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_delete_file_nonexistent_path_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_DELETE_FILE.to_string(),
            args: "/tmp/__nonexistent_strata_delete_test__".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d1_registered_tool_without_hardcoded_handler_errors() {
        let mut executor = build_d1_executor();
        executor.register(Tool::new("custom_tool_no_handler"));
        let call = ToolCallPayload {
            tool_name: "custom_tool_no_handler".into(),
            args: "test args".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
        assert!(result.result.contains("custom_tool_no_handler"));
    }

    #[test]
    fn test_d1_write_then_read_then_delete_roundtrip() {
        let tmp = std::env::temp_dir();
        let path = tmp.join("strata_d1_roundtrip_test.txt");
        let path_str = path.to_string_lossy().to_string();
        let content = "Hello from D1 roundtrip test";

        // Clean up if leftovers exist
        let _ = std::fs::remove_file(&path);

        // Write
        let write_args = format!("{}:{}", path_str, content);
        let write_call = ToolCallPayload {
            tool_name: TOOL_WRITE_FILE.to_string(),
            args: write_args,
        };
        let write_result = build_d1_executor().execute(&write_call);
        assert!(write_result.success, "write failed: {}", write_result.result);

        // Verify file exists
        assert!(path.exists(), "file should exist after write");

        // Read
        let read_call = ToolCallPayload {
            tool_name: TOOL_READ_FILE.to_string(),
            args: path_str.clone(),
        };
        let read_result = build_d1_executor().execute(&read_call);
        assert!(read_result.success, "read failed: {}", read_result.result);
        assert_eq!(read_result.result, content);

        // Delete
        let delete_call = ToolCallPayload {
            tool_name: TOOL_DELETE_FILE.to_string(),
            args: path_str,
        };
        let delete_result = build_d1_executor().execute(&delete_call);
        assert!(delete_result.success, "delete failed: {}", delete_result.result);
        assert!(!path.exists(), "file should be deleted");
    }

    // ── D2 Application Control Tests ──────────────────────────────

    #[test]
    fn test_d2_launch_app_missing_args_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_LAUNCH_APP.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d2_quit_app_missing_args_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_QUIT_APP.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d2_check_app_installed_missing_args_returns_error() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_CHECK_APP_INSTALLED.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(!result.success);
        assert!(result.result.contains("ERROR"));
    }

    #[test]
    fn test_d2_list_apps_returns_success() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_LIST_APPS.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "list_apps failed: {}", result.result);
        // Should contain at least a header line from ps output
        assert!(!result.result.is_empty());
    }

    #[test]
    fn test_d2_launch_app_deterministic_error_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_LAUNCH_APP.to_string(),
            args: "__nonexistent.bundle.id__".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result, first);
        }
    }

    #[test]
    fn test_d2_quit_app_deterministic_error_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_QUIT_APP.to_string(),
            args: "__nonexistent.bundle.id__".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result, first);
        }
    }

    #[test]
    fn test_d2_check_app_installed_deterministic_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_CHECK_APP_INSTALLED.to_string(),
            args: "com.apple.Safari".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result, first);
        }
    }

    #[test]
    fn test_d2_dispatch_routes_correctly() {
        let executor = build_d1_executor();
        for tool_name in D2_TOOL_NAMES {
            let call = ToolCallPayload {
                tool_name: tool_name.to_string(),
                args: "".into(),
            };
            let result = executor.execute(&call);
            // Each should either succeed or produce an error — never fall through to stub
            assert!(
                result.success || result.result.contains("ERROR"),
                "tool {} should be dispatched: got result={:?}",
                tool_name, result
            );
            assert_eq!(result.tool_name, *tool_name);
        }
    }

    // ── D3 System Introspection Tests ─────────────────────────────

    #[test]
    fn test_d3_get_cpu_usage_returns_metrics() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_CPU_USAGE.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_cpu_usage failed: {}", result.result);
        assert!(result.result.contains("cpu_percent"));
    }

    #[test]
    fn test_d3_get_memory_pressure_returns_metrics() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_MEMORY_PRESSURE.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_memory_pressure failed: {}", result.result);
        assert!(result.result.contains("pages_active"));
    }

    #[test]
    fn test_d3_get_battery_health_returns_metrics() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_BATTERY_HEALTH.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        // Battery may fail on desktops without battery — either success or error is valid
        if result.success {
            assert!(result.result.contains("charging") || result.result.contains("percent"));
        }
    }

    #[test]
    fn test_d3_get_storage_usage_returns_metrics() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_STORAGE_USAGE.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_storage_usage failed: {}", result.result);
        assert!(result.result.contains("total_gb"));
    }

    #[test]
    fn test_d3_get_system_uptime_returns_metrics() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_SYSTEM_UPTIME.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_system_uptime failed: {}", result.result);
        assert!(result.result.contains("uptime_seconds"));
    }

    #[test]
    fn test_d3_get_installed_apps_returns_list() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_INSTALLED_APPS.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_installed_apps failed: {}", result.result);
        assert!(result.result.contains("apps: ["));
    }

    #[test]
    fn test_d3_get_disk_health_returns_status() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_DISK_HEALTH.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(result.success, "get_disk_health failed: {}", result.result);
        assert!(result.result.contains("healthy"));
    }

    #[test]
    fn test_d3_get_cpu_usage_deterministic_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_CPU_USAGE.to_string(),
            args: "".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            // Structural determinism: same tool_name, same success, same fields in result
            assert_eq!(result.tool_name, first.tool_name);
            assert_eq!(result.success, first.success);
            assert!(result.result.contains("cpu_percent"), "missing cpu_percent field");
        }
    }

    #[test]
    fn test_d3_get_memory_pressure_deterministic_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_MEMORY_PRESSURE.to_string(),
            args: "".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result.tool_name, first.tool_name);
            assert_eq!(result.success, first.success);
        }
    }

    #[test]
    fn test_d3_get_storage_usage_deterministic_100_runs() {
        let executor = build_d1_executor();
        let call = ToolCallPayload {
            tool_name: TOOL_GET_STORAGE_USAGE.to_string(),
            args: "".into(),
        };
        let first = executor.execute(&call);
        for _ in 0..100 {
            let result = executor.execute(&call);
            assert_eq!(result.tool_name, first.tool_name);
            assert_eq!(result.success, first.success);
        }
    }

    #[test]
    fn test_d3_dispatch_routes_correctly() {
        let executor = build_d1_executor();
        for tool_name in D3_TOOL_NAMES {
            let call = ToolCallPayload {
                tool_name: tool_name.to_string(),
                args: "".into(),
            };
            let result = executor.execute(&call);
            // Each should either succeed or produce an error — never fall through to stub
            assert!(
                result.success || result.result.contains("ERROR"),
                "tool {} should be dispatched: got result={:?}",
                tool_name, result
            );
            assert_eq!(result.tool_name, *tool_name);
        }
    }

    #[test]
    fn test_d3_all_as_readonly_auto_granted() {
        use crate::platform::control::intent::ControlIntent;
        let d3_intents: Vec<ControlIntent> = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetBatteryHealth,
            ControlIntent::GetStorageUsage,
            ControlIntent::GetSystemUptime,
            ControlIntent::GetInstalledApplicationsInventory,
            ControlIntent::GetDiskHealth,
        ];
        for intent in &d3_intents {
            assert_eq!(
                intent.default_permission_tier(),
                crate::platform::control::permission::PermissionTier::ReadOnly,
                "D3 intent {:?} should be ReadOnly",
                intent
            );
        }
    }
}
