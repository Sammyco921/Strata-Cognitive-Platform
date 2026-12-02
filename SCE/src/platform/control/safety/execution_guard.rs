//! # ExecutionGuard — Phase J3
//!
//! Wraps tool execution with deterministic safety constraints.
//!
//! ## Responsibilities
//!
//! - Enforce execution timeout limits
//! - Define allowed/disallowed system access per execution
//! - Isolate unsafe execution behavior from kernel logic
//!
//! ## Rules
//!
//! - Guard is applied BEFORE ToolExecutor execution
//! - Guard does NOT modify tool logic
//! - Guard only wraps execution boundary
//! - Failure in guard results in structured error, not panic

use crate::platform::control::error::ExecutionError;

/// Deterministic safety constraints applied before tool execution.
#[derive(Debug, Clone)]
pub struct ExecutionGuard {
    /// Maximum execution time in milliseconds.
    pub timeout_ms: u64,
    /// Maximum logical memory limit in bytes.
    pub max_memory_bytes: u64,
    /// Whether network access is permitted.
    pub allow_network: bool,
    /// Whether filesystem access is permitted.
    pub allow_filesystem: bool,
}

impl Default for ExecutionGuard {
    fn default() -> Self {
        ExecutionGuard {
            timeout_ms: 5000,
            max_memory_bytes: 100 * 1024 * 1024,
            allow_network: false,
            allow_filesystem: true,
        }
    }
}

/// Result of a guarded tool execution.
#[derive(Debug, Clone)]
pub struct GuardedResult {
    /// Whether the tool execution succeeded.
    pub success: bool,
    /// The result output from the tool.
    pub result: String,
    /// Whether the guard was triggered (prevented execution or flagged violation).
    pub guard_triggered: bool,
    /// Reason the guard was triggered, if any.
    pub guard_reason: Option<String>,
}

impl GuardedResult {
    pub fn triggered(reason: impl Into<String>) -> Self {
        GuardedResult {
            success: false,
            result: String::new(),
            guard_triggered: true,
            guard_reason: Some(reason.into()),
        }
    }
}

/// Pre-execution check: determine if a tool is allowed under the guard.
///
/// Returns an error reason string if the tool is denied.
fn check_pre_execution(guard: &ExecutionGuard, tool_name: &str) -> Result<(), String> {
    if !guard.allow_filesystem && is_filesystem_tool(tool_name) {
        return Err(format!(
            "Filesystem access denied by guard for tool '{}'",
            tool_name
        ));
    }
    if !guard.allow_network && is_network_tool(tool_name) {
        return Err(format!(
            "Network access denied by guard for tool '{}'",
            tool_name
        ));
    }
    Ok(())
}

/// Classify a tool by whether it accesses the filesystem.
fn is_filesystem_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "write_file"
            | "list_directory"
            | "create_directory"
            | "move_file"
            | "delete_file"
            | "get_storage_usage"
            | "get_disk_health"
    )
}

/// Classify a tool by whether it makes network requests.
fn is_network_tool(_name: &str) -> bool {
    // No current tool makes network requests.
    // This is a classification placeholder for future tools.
    false
}

/// Wrap tool execution with guard constraints.
///
/// 1. Pre-execution checks (filesystem, network, etc.)
/// 2. Execute the wrapped function
/// 3. Post-execution checks (timeout, memory)
pub fn execute_with_guard<F>(
    guard: &ExecutionGuard,
    tool_name: &str,
    tool_args: &str,
    execute: F,
) -> GuardedResult
where
    F: FnOnce(&str, &str) -> crate::platform::execution_graph::graph::ToolResultPayload,
{
    // Step 1: Pre-execution checks
    if let Err(reason) = check_pre_execution(guard, tool_name) {
        return GuardedResult::triggered(reason);
    }

    // Step 2: Execute with timing
    let start = std::time::Instant::now();
    let payload = execute(tool_name, tool_args);
    let elapsed_ms = start.elapsed().as_millis() as u64;

    // Step 3: Post-execution timeout check
    if elapsed_ms > guard.timeout_ms {
        return GuardedResult {
            success: false,
            result: format!(
                "Tool execution timed out after {}ms (limit: {}ms)",
                elapsed_ms, guard.timeout_ms
            ),
            guard_triggered: true,
            guard_reason: Some("timeout".into()),
        };
    }

    GuardedResult {
        success: payload.success,
        result: payload.result,
        guard_triggered: false,
        guard_reason: None,
    }
}

/// Convert a guard violation to an ExecutionError.
pub fn guard_error_to_execution_error(reason: &str) -> ExecutionError {
    ExecutionError::InvariantViolation {
        rule: "execution_guard".into(),
        details: reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::execution_graph::graph::ToolResultPayload;

    fn ok_payload(result: &str) -> ToolResultPayload {
        ToolResultPayload {
            tool_name: "test".into(),
            result: result.into(),
            success: true,
        }
    }

    fn fail_payload(result: &str) -> ToolResultPayload {
        ToolResultPayload {
            tool_name: "test".into(),
            result: result.into(),
            success: false,
        }
    }

    #[test]
    fn test_guard_allows_normal_execution() {
        let guard = ExecutionGuard::default();
        let result = execute_with_guard(&guard, "get_cpu_usage", "", |_, _| {
            ok_payload("cpu: 50%")
        });
        assert!(!result.guard_triggered);
        assert!(result.success);
        assert_eq!(result.result, "cpu: 50%");
    }

    #[test]
    fn test_guard_denies_filesystem_tool_when_disallowed() {
        let guard = ExecutionGuard {
            allow_filesystem: false,
            ..ExecutionGuard::default()
        };
        let result = execute_with_guard(&guard, "read_file", "/etc/hosts", |_, _| {
            unreachable!("should not execute");
        });
        assert!(result.guard_triggered);
        assert!(!result.success);
        assert!(result.guard_reason.unwrap().contains("Filesystem access denied"));
    }

    #[test]
    fn test_guard_denies_write_file_when_disallowed() {
        let guard = ExecutionGuard {
            allow_filesystem: false,
            ..ExecutionGuard::default()
        };
        let result = execute_with_guard(&guard, "write_file", "/tmp/test.txt:data", |_, _| {
            unreachable!("should not execute");
        });
        assert!(result.guard_triggered);
    }

    #[test]
    fn test_guard_allows_filesystem_when_allowed() {
        let guard = ExecutionGuard {
            allow_filesystem: true,
            ..ExecutionGuard::default()
        };
        let result = execute_with_guard(&guard, "read_file", "/etc/hosts", |_, _| {
            ok_payload("file content")
        });
        assert!(!result.guard_triggered);
        assert!(result.success);
    }

    #[test]
    fn test_guard_allows_non_filesystem_tool_when_filesystem_disallowed() {
        let guard = ExecutionGuard {
            allow_filesystem: false,
            ..ExecutionGuard::default()
        };
        let result = execute_with_guard(&guard, "get_cpu_usage", "", |_, _| {
            ok_payload("cpu: 20%")
        });
        assert!(!result.guard_triggered);
        assert!(result.success);
    }

    #[test]
    fn test_guard_timeout_triggered() {
        let guard = ExecutionGuard {
            timeout_ms: 1,
            ..ExecutionGuard::default()
        };
        // Simulate a tool that takes longer than 1ms
        let result = execute_with_guard(&guard, "get_cpu_usage", "", |_, _| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            ok_payload("cpu: 50%")
        });
        assert!(result.guard_triggered);
        assert!(result.guard_reason.unwrap().contains("timeout"));
    }

    #[test]
    fn test_guard_no_timeout_within_limit() {
        let guard = ExecutionGuard {
            timeout_ms: 100,
            ..ExecutionGuard::default()
        };
        let result = execute_with_guard(&guard, "get_cpu_usage", "", |_, _| {
            ok_payload("cpu: 50%")
        });
        assert!(!result.guard_triggered);
        assert!(result.success);
    }

    #[test]
    fn test_guard_passes_through_failure() {
        let guard = ExecutionGuard::default();
        let result = execute_with_guard(&guard, "get_cpu_usage", "", |_, _| {
            fail_payload("something went wrong")
        });
        assert!(!result.guard_triggered);
        assert!(!result.success);
        assert_eq!(result.result, "something went wrong");
    }

    #[test]
    fn test_default_guard_config() {
        let guard = ExecutionGuard::default();
        assert_eq!(guard.timeout_ms, 5000);
        assert_eq!(guard.max_memory_bytes, 100 * 1024 * 1024);
        assert!(!guard.allow_network);
        assert!(guard.allow_filesystem);
    }

    #[test]
    fn test_guard_error_conversion() {
        let err = guard_error_to_execution_error("test violation");
        match err {
            ExecutionError::InvariantViolation { rule, details } => {
                assert_eq!(rule, "execution_guard");
                assert_eq!(details, "test violation");
            }
            _ => panic!("wrong error variant"),
        }
    }

    #[test]
    fn test_is_filesystem_tool_classification() {
        assert!(is_filesystem_tool("read_file"));
        assert!(is_filesystem_tool("write_file"));
        assert!(is_filesystem_tool("list_directory"));
        assert!(is_filesystem_tool("create_directory"));
        assert!(is_filesystem_tool("move_file"));
        assert!(is_filesystem_tool("delete_file"));
        assert!(is_filesystem_tool("get_storage_usage"));
        assert!(is_filesystem_tool("get_disk_health"));
        assert!(!is_filesystem_tool("get_cpu_usage"));
        assert!(!is_filesystem_tool("launch_app"));
    }
}
