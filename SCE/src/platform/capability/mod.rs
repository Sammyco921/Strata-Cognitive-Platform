//! # CAPABILITY GRAPH — STRATA v0.27
//!
//! The Capability Graph is a static, deterministic lookup table that maps
//! ControlIntent → Capability → ToolContract.
//!
//! ## Core Principles
//!
//! - NO heuristics, scoring, or AI-based selection
//! - NO probabilistic matching
//! - ALL lookups are deterministic BTreeMap operations
//! - Same intent + same graph → same capability match (guaranteed)
//! - Completely static after construction — no runtime mutation

pub mod contract;
pub mod matcher;
pub mod schema;

use crate::platform::capability::contract::ToolContract;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::permission::PermissionTier;
use crate::platform::control::surface::ControlSurfaceType;
use std::collections::BTreeMap;

/// Unique identifier for a capability node.
pub type CapabilityId = String;

/// A deterministic tag derived from ControlIntent variant.
///
/// Extracted via pure enum discriminant — no interpretation, no AI.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IntentTag(pub String);

impl IntentTag {
    /// Derive tag from a ControlIntent — pure function, no state access.
    pub fn from_intent(intent: &ControlIntent) -> Self {
        let tag = match intent {
            ControlIntent::FileRead { .. } => "file_read",
            ControlIntent::FileWrite { .. } => "file_write",
            ControlIntent::FileListDirectory { .. } => "file_list_directory",
            ControlIntent::FileCreateDirectory { .. } => "file_create_directory",
            ControlIntent::FileMove { .. } => "file_move",
            ControlIntent::FileDelete { .. } => "file_delete",
            ControlIntent::FileSearch { .. } => "file_search",
            ControlIntent::LaunchApplication { .. } => "launch_application",
            ControlIntent::QuitApplication { .. } => "quit_application",
            ControlIntent::ListRunningApplications => "list_running_applications",
            ControlIntent::CheckApplicationInstalled { .. } => "check_application_installed",
            ControlIntent::BrowserAction { action, .. } => match action {
                crate::platform::control::intent::BrowserAction::Navigate => "browser_navigate",
                crate::platform::control::intent::BrowserAction::Click { .. } => "browser_click",
                crate::platform::control::intent::BrowserAction::Extract { .. } => "browser_extract",
                crate::platform::control::intent::BrowserAction::Fill { .. } => "browser_fill",
            },
            ControlIntent::WindowAction { action, .. } => match action {
                crate::platform::control::intent::WindowAction::Focus => "window_focus",
                crate::platform::control::intent::WindowAction::Minimize => "window_minimize",
                crate::platform::control::intent::WindowAction::Close => "window_close",
                crate::platform::control::intent::WindowAction::Resize { .. } => "window_resize",
                crate::platform::control::intent::WindowAction::Screenshot => "window_screenshot",
            },
            ControlIntent::SystemDiagnostics { .. } => "system_diagnostics",
            ControlIntent::CompatibilityCheck { .. } => "compatibility_check",
            ControlIntent::PerformanceSummary { .. } => "performance_summary",
            ControlIntent::ResourceAwareness { .. } => "resource_awareness",
            ControlIntent::GetStorageUsage => "get_storage_usage",
            ControlIntent::GetMemoryPressure => "get_memory_pressure",
            ControlIntent::GetBatteryHealth => "get_battery_health",
            ControlIntent::GetCPUUsage => "get_cpu_usage",
            ControlIntent::GetSystemUptime => "get_system_uptime",
            ControlIntent::GetInstalledApplicationsInventory => "get_installed_applications_inventory",
            ControlIntent::GetDiskHealth => "get_disk_health",
            ControlIntent::MultiStepTask { .. } => "multi_step_task",
            ControlIntent::ChainedToolExecution { .. } => "chained_tool_execution",
            ControlIntent::StructuredTaskGraph { .. } => "structured_task_graph",
            ControlIntent::Composite(_) => "composite",
            ControlIntent::Distributed(_) => "distributed",
        };
        IntentTag(tag.to_string())
    }
}

/// A resolved capability in the graph.
///
/// Maps an intent tag to a concrete tool contract and execution metadata.
#[derive(Debug, Clone)]
pub struct CapabilityNode {
    pub id: CapabilityId,
    pub surface: ControlSurfaceType,
    pub intent_tag: IntentTag,
    pub required_permission: PermissionTier,
    pub tool_contract: ToolContract,
    pub deterministic_signature: u64,
}

/// The capability graph.
///
/// A static BTreeMap keyed by IntentTag.
/// NO mutation after construction. ALL lookups are O(log n) BTreeMap::get().
#[derive(Debug, Clone)]
pub struct CapabilityGraph {
    nodes: BTreeMap<IntentTag, CapabilityNode>,
}

impl CapabilityGraph {
    pub fn new(nodes: Vec<CapabilityNode>) -> Self {
        let mut map = BTreeMap::new();
        for node in nodes {
            let tag = node.intent_tag.clone();
            map.insert(tag, node);
        }
        CapabilityGraph { nodes: map }
    }

    /// Deterministically match an intent to a capability node.
    ///
    /// Pure lookup — extracts IntentTag, queries BTreeMap, returns node.
    /// Same intent always returns the same result.
    pub fn match_intent(&self, intent: &ControlIntent) -> Option<&CapabilityNode> {
        let tag = IntentTag::from_intent(intent);
        self.nodes.get(&tag)
    }

    /// Get a capability node by ID.
    pub fn get_by_id(&self, id: &CapabilityId) -> Option<&CapabilityNode> {
        self.nodes.values().find(|n| n.id == *id)
    }

    /// List all capability IDs.
    pub fn list_capabilities(&self) -> Vec<CapabilityId> {
        self.nodes.keys().map(|t| t.0.clone()).collect()
    }

    /// Number of registered capabilities.
    pub fn capability_count(&self) -> usize {
        self.nodes.len()
    }

    /// Iterate over all capability nodes.
    pub fn all_nodes(&self) -> Vec<&CapabilityNode> {
        self.nodes.values().collect()
    }
}



/// Build the standard capability graph for the STRATA platform.
///
/// This is the ONLY place capability→tool mappings are defined.
/// Called once during CompositionRoot construction.
pub fn build_standard_capability_graph() -> CapabilityGraph {
    use crate::platform::capability::contract::*;
    use crate::platform::control::surface::ControlSurfaceType::*;
    use crate::platform::control::permission::PermissionTier::*;

    let nodes = vec![
        // ── Desktop Surface (D1) — all tool names registered in ToolExecutor ──
        CapabilityNode {
            id: "cap_file_read".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_read".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "read_file".into(),
                input_schema: SchemaRef::new("file_read_input",
                    r#"{"path": {"type": "string", "description": "absolute file path"}}"#),
                output_schema: SchemaRef::new("file_read_output",
                    r#"{"content": {"type": "string", "description": "file contents"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x01a1b2c3,
        },
        CapabilityNode {
            id: "cap_file_write".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_write".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "write_file".into(),
                input_schema: SchemaRef::new("file_write_input",
                    r#"{"path": {"type": "string"}, "content": {"type": "string"}}"#),
                output_schema: SchemaRef::new("file_write_output",
                    r#"{"bytes_written": {"type": "integer"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x02b2c3d4,
        },
        CapabilityNode {
            id: "cap_file_move".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_move".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "move_file".into(),
                input_schema: SchemaRef::new("file_move_input",
                    r#"{"source": {"type": "string"}, "destination": {"type": "string"}}"#),
                output_schema: SchemaRef::new("file_move_output",
                    r#"{"success": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x03c3d4e5,
        },
        CapabilityNode {
            id: "cap_file_list_directory".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_list_directory".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "list_directory".into(),
                input_schema: SchemaRef::new("file_list_directory_input",
                    r#"{"path": {"type": "string", "description": "absolute directory path"}}"#),
                output_schema: SchemaRef::new("file_list_directory_output",
                    r#"{"entries": {"type": "array", "items": {"type": "string"}}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x11a1b2c3,
        },
        CapabilityNode {
            id: "cap_file_create_directory".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_create_directory".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "create_directory".into(),
                input_schema: SchemaRef::new("file_create_directory_input",
                    r#"{"path": {"type": "string", "description": "absolute directory path"}}"#),
                output_schema: SchemaRef::new("file_create_directory_output",
                    r#"{"success": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x12b2c3d4,
        },
        CapabilityNode {
            id: "cap_file_delete".into(),
            surface: Desktop,
            intent_tag: IntentTag("file_delete".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "delete_file".into(),
                input_schema: SchemaRef::new("file_delete_input",
                    r#"{"path": {"type": "string", "description": "absolute file path"}}"#),
                output_schema: SchemaRef::new("file_delete_output",
                    r#"{"success": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x13c3d4e5,
        },
        CapabilityNode {
            id: "cap_launch_app".into(),
            surface: Desktop,
            intent_tag: IntentTag("launch_application".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "launch_app".into(),
                input_schema: SchemaRef::new("launch_app_input",
                    r#"{"bundle_id": {"type": "string"}, "args": {"type": "array", "items": {"type": "string"}}}"#),
                output_schema: SchemaRef::new("launch_app_output",
                    r#"{"pid": {"type": "integer"}, "success": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Async,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x05e5f6a7,
        },

        // ── Application Control Surface (D2) ─────────────────────
        CapabilityNode {
            id: "cap_quit_application".into(),
            surface: Desktop,
            intent_tag: IntentTag("quit_application".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "quit_app".into(),
                input_schema: SchemaRef::new("quit_app_input",
                    r#"{"bundle_id": {"type": "string", "description": "bundle identifier of app to quit"}}"#),
                output_schema: SchemaRef::new("quit_app_output",
                    r#"{"success": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x14d4e5f6,
        },
        CapabilityNode {
            id: "cap_list_running_applications".into(),
            surface: Desktop,
            intent_tag: IntentTag("list_running_applications".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "list_apps".into(),
                input_schema: SchemaRef::new("list_apps_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("list_apps_output",
                    r#"{"apps": {"type": "array", "items": {"type": "object"}}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x15e5f6a7,
        },
        CapabilityNode {
            id: "cap_check_application_installed".into(),
            surface: Desktop,
            intent_tag: IntentTag("check_application_installed".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "check_app_installed".into(),
                input_schema: SchemaRef::new("check_app_installed_input",
                    r#"{"bundle_id": {"type": "string", "description": "bundle identifier to check"}}"#),
                output_schema: SchemaRef::new("check_app_installed_output",
                    r#"{"installed": {"type": "boolean"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x16f6a7b8,
        },

        // ── System Introspection (D3) ─────────────────────────────
        CapabilityNode {
            id: "cap_get_cpu_usage".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_cpu_usage".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_cpu_usage".into(),
                input_schema: SchemaRef::new("get_cpu_usage_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_cpu_usage_output",
                    r#"{"cpu_percent": {"type": "number"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x11a2b3c4,
        },
        CapabilityNode {
            id: "cap_get_memory_pressure".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_memory_pressure".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_memory_pressure".into(),
                input_schema: SchemaRef::new("get_memory_pressure_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_memory_pressure_output",
                    r#"{"pages_active": {"type": "integer"}, "pages_wired": {"type": "integer"}, "pages_free": {"type": "integer"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x22b3c4d5,
        },
        CapabilityNode {
            id: "cap_get_battery_health".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_battery_health".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_battery_health".into(),
                input_schema: SchemaRef::new("get_battery_health_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_battery_health_output",
                    r#"{"charging": {"type": "boolean"}, "percent": {"type": "number"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x33c4d5e6,
        },
        CapabilityNode {
            id: "cap_get_storage_usage".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_storage_usage".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_storage_usage".into(),
                input_schema: SchemaRef::new("get_storage_usage_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_storage_usage_output",
                    r#"{"total_gb": {"type": "number"}, "used_gb": {"type": "number"}, "free_gb": {"type": "number"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x44d5e6f7,
        },
        CapabilityNode {
            id: "cap_get_system_uptime".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_system_uptime".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_system_uptime".into(),
                input_schema: SchemaRef::new("get_system_uptime_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_system_uptime_output",
                    r#"{"uptime_seconds": {"type": "number"}, "boot_time": {"type": "string"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x55e6f7a8,
        },
        CapabilityNode {
            id: "cap_get_installed_applications_inventory".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_installed_applications_inventory".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_installed_applications_inventory".into(),
                input_schema: SchemaRef::new("get_installed_applications_inventory_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_installed_applications_inventory_output",
                    r#"{"apps": {"type": "array", "items": {"type": "string"}}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x66f7a8b9,
        },
        CapabilityNode {
            id: "cap_get_disk_health".into(),
            surface: SystemIntelligence,
            intent_tag: IntentTag("get_disk_health".into()),
            required_permission: ReadOnly,
            tool_contract: ToolContract {
                tool_name: "get_disk_health".into(),
                input_schema: SchemaRef::new("get_disk_health_input",
                    r#"{}"#),
                output_schema: SchemaRef::new("get_disk_health_output",
                    r#"{"healthy": {"type": "boolean"}, "raw": {"type": "string"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::SideEffecting,
            },
            deterministic_signature: 0x77a8b9c0,
        },

        // ── Pipeline-Handled Workflow Capabilities ────────────────
        // These capabilities do NOT dispatch to individual tool handlers.
        // Instead, the pipeline handles them internally by flattening
        // sub-intents or chaining tool calls. Their tool_name entries
        // are registered in ToolExecutor for R2 compliance only.
        CapabilityNode {
            id: "cap_multi_step_task".into(),
            surface: Workflow,
            intent_tag: IntentTag("multi_step_task".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "multi_step_executor".into(),
                input_schema: SchemaRef::new("multi_step_input",
                    r#"{"steps": {"type": "array"}}"#),
                output_schema: SchemaRef::new("multi_step_output",
                    r#"{"results": {"type": "array"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::Pure,
            },
            deterministic_signature: 0x0e1e2f30,
        },
        CapabilityNode {
            id: "cap_chained_tool".into(),
            surface: Workflow,
            intent_tag: IntentTag("chained_tool_execution".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "chained_executor".into(),
                input_schema: SchemaRef::new("chained_tool_input",
                    r#"{"chain": {"type": "array", "items": {"type": "object"}}}"#),
                output_schema: SchemaRef::new("chained_tool_output",
                    r#"{"results": {"type": "array"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::Pure,
            },
            deterministic_signature: 0x0f2f3041,
        },
        CapabilityNode {
            id: "cap_task_graph".into(),
            surface: Workflow,
            intent_tag: IntentTag("structured_task_graph".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "task_graph_executor".into(),
                input_schema: SchemaRef::new("task_graph_input",
                    r#"{"nodes": {"type": "array"}, "edges": {"type": "array"}}"#),
                output_schema: SchemaRef::new("task_graph_output",
                    r#"{"results": {"type": "object"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::Pure,
            },
            deterministic_signature: 0x10304152,
        },

        // ── Composite Surface (D4) ────────────────────────────────
        CapabilityNode {
            id: "cap_composite".into(),
            surface: Workflow,
            intent_tag: IntentTag("composite".into()),
            required_permission: UserConfirmed,
            tool_contract: ToolContract {
                tool_name: "composite_executor".into(),
                input_schema: SchemaRef::new("composite_input",
                    r#"{"composite": {"type": "object"}}"#),
                output_schema: SchemaRef::new("composite_output",
                    r#"{"results": {"type": "array"}}"#),
                execution_mode: ExecutionMode::Sync,
                determinism_class: DeterminismClass::Pure,
            },
            deterministic_signature: 0x88888888,
        },
    ];

    CapabilityGraph::new(nodes)
}
