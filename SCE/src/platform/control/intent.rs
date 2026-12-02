//! Control surface intent types.
//!
//! Each variant is a structured representation of a user or system intent
//! that maps to a control action. All intents share the same pipeline —
//! no surface bypasses the Control Layer.

use crate::platform::control::permission::PermissionTier;

/// Structured user or system intent.
///
/// Each variant maps 1:1 to a resolved ControlAction via the pipeline.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlIntent {
    // ── Desktop Control Surface (D1) ──────────────────────────────
    FileRead {
        path: String,
    },
    FileWrite {
        path: String,
        content: String,
    },
    FileListDirectory {
        path: String,
    },
    FileCreateDirectory {
        path: String,
    },
    FileMove {
        source: String,
        destination: String,
    },
    FileDelete {
        path: String,
    },
    FileSearch {
        query: String,
        root_path: Option<String>,
    },
    LaunchApplication {
        bundle_id: String,
        args: Vec<String>,
    },
    BrowserAction {
        action: BrowserAction,
        url: String,
    },
    WindowAction {
        action: WindowAction,
        target: String,
    },

    // ── Application Control Surface (D2) ─────────────────────────
    QuitApplication {
        bundle_id: String,
    },
    ListRunningApplications,
    CheckApplicationInstalled {
        bundle_id: String,
    },

    // ── System Intelligence Surface (D3) ──────────────────────────
    SystemDiagnostics {
        category: DiagCategory,
    },
    CompatibilityCheck {
        application: String,
        system_version: String,
    },
    PerformanceSummary {
        scope: PerfScope,
    },
    ResourceAwareness {
        resource: ResourceType,
    },

    // ── System Introspection (D3) ─────────────────────────────────
    GetStorageUsage,
    GetMemoryPressure,
    GetBatteryHealth,
    GetCPUUsage,
    GetSystemUptime,
    GetInstalledApplicationsInventory,
    GetDiskHealth,

    // ── Workflow Control Surface (D3) ─────────────────────────────
    MultiStepTask {
        steps: Vec<ControlIntent>,
    },
    ChainedToolExecution {
        chain: Vec<ToolSpec>,
    },
    StructuredTaskGraph {
        graph: TaskGraph,
    },

    // ── Composite Control (D4) ────────────────────────────────────
    Composite(CompositeIntent),

    // ── Distributed Control (D6) ───────────────────────────────────
    Distributed(String),
}

/// Default permission tier for each intent.
impl ControlIntent {
    pub fn default_permission_tier(&self) -> PermissionTier {
        match self {
            ControlIntent::FileRead { .. }
            | ControlIntent::FileListDirectory { .. }
            | ControlIntent::FileSearch { .. }
            | ControlIntent::ListRunningApplications
            | ControlIntent::CheckApplicationInstalled { .. }
            | ControlIntent::SystemDiagnostics { .. }
            | ControlIntent::CompatibilityCheck { .. }
            | ControlIntent::PerformanceSummary { .. }
            | ControlIntent::ResourceAwareness { .. }
            | ControlIntent::GetStorageUsage
            | ControlIntent::GetMemoryPressure
            | ControlIntent::GetBatteryHealth
            | ControlIntent::GetCPUUsage
            | ControlIntent::GetSystemUptime
            | ControlIntent::GetInstalledApplicationsInventory
            | ControlIntent::GetDiskHealth => {
                PermissionTier::ReadOnly
            }

            ControlIntent::FileWrite { .. }
            | ControlIntent::FileCreateDirectory { .. }
            | ControlIntent::FileMove { .. }
            | ControlIntent::FileDelete { .. }
            | ControlIntent::LaunchApplication { .. }
            | ControlIntent::QuitApplication { .. }
            | ControlIntent::BrowserAction { .. }
            | ControlIntent::WindowAction { .. }
            | ControlIntent::ChainedToolExecution { .. }
            | ControlIntent::StructuredTaskGraph { .. } => {
                PermissionTier::UserConfirmed
            }

            ControlIntent::MultiStepTask { steps } => {
                steps
                    .iter()
                    .map(|s| s.default_permission_tier())
                    .max()
                    .unwrap_or(PermissionTier::ReadOnly)
            }
            ControlIntent::Composite(composite) => composite.default_permission_tier(),
            ControlIntent::Distributed(_) => PermissionTier::ReadOnly,
        }
    }
}

// ── Composite Types (D4) ─────────────────────────────────────────

/// A composite intent grouping multiple sub-intents.
#[derive(Debug, Clone, PartialEq)]
pub enum CompositeIntent {
    /// Execute all intents in order, no branching.
    Batch(Vec<ControlIntent>),
    /// Evaluate a predicate, then execute the matching branch.
    Conditional {
        if_intent: Box<ControlIntent>,
        then_intent: Box<ControlIntent>,
        else_intent: Option<Box<ControlIntent>>,
    },
    /// Execute intents sequentially in strict order.
    Sequential(Vec<ControlIntent>),
}

impl CompositeIntent {
    /// Maximum permission tier across all sub-intents.
    pub fn default_permission_tier(&self) -> PermissionTier {
        match self {
            CompositeIntent::Batch(intents) | CompositeIntent::Sequential(intents) => {
                intents
                    .iter()
                    .map(|i| i.default_permission_tier())
                    .max()
                    .unwrap_or(PermissionTier::ReadOnly)
            }
            CompositeIntent::Conditional {
                if_intent: _,
                then_intent,
                else_intent,
            } => {
                let mut tiers = vec![then_intent.default_permission_tier()];
                if let Some(e) = else_intent {
                    tiers.push(e.default_permission_tier());
                }
                tiers.into_iter().max().unwrap_or(PermissionTier::ReadOnly)
            }
        }
    }
}

/// Whether composite execution stops on first failure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExecutionPolicy {
    FailFast,
    BestEffort,
}

// ── Sub-types ─────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum BrowserAction {
    Navigate,
    Click { selector: String },
    Extract { selector: String },
    Fill { selector: String, value: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum WindowAction {
    Focus,
    Minimize,
    Close,
    Resize { width: u32, height: u32 },
    Screenshot,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiagCategory {
    Cpu,
    Memory,
    Disk,
    Network,
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerfScope {
    System,
    Process(String),
    Recent(u64), // seconds
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResourceType {
    Cpu,
    Memory,
    Disk,
    Battery,
    Network,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub tool_name: String,
    pub args: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskGraph {
    pub nodes: Vec<TaskNode>,
    pub edges: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskNode {
    pub id: String,
    pub intent: Box<ControlIntent>,
    pub depends_on: Vec<String>,
}
