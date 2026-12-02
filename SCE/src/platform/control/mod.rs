//! # CONTROL LAYER — STRATA v0.27
//!
//! The Control Layer sits between ExternalApi (user/system intent interface)
//! and the Tool Runtime (safe execution boundary). It is responsible for:
//!
//! 1. Translating user intent into structured control actions
//! 2. Matching intents to capabilities via CapabilityGraph (deterministic)
//! 3. Requesting permissions for sensitive operations
//! 4. Enforcing user-approved access boundaries
//! 5. Logging all control decisions as events
//!
//! ## Pipeline (v0.27)
//!
//! ```text
//! ControlIntent
//!   → CapabilityGraph.match_intent()     [deterministic lookup]
//!   → ControlLayer.validate_permissions() [permission check]
//!   → ControlPipeline.dispatch()          [stateless tool dispatch]
//!   → ControlLayer.emit_control_event()   [event log]
//! ```
//!
//! ## Architecture rules
//!
//! - MUST NOT bypass CompositionRoot
//! - MUST NOT execute OS commands directly
//! - MUST NOT instantiate runtime objects
//! - MUST NOT perform hidden scheduling or background execution
//! - MUST NOT maintain hidden state
//! - ALL actions must be traceable to a ControlEvent
//! - Determinism must remain intact across Control Layer usage

pub mod composite;
pub mod error;
pub mod event;
pub mod execution_state;
pub mod intent;
pub mod migration;
pub mod mode;
pub mod permission;
pub mod pipeline;
pub mod replay;
pub mod replay_engine;
pub mod safety;
pub mod schema;
pub mod surface;
pub mod task_graph;
pub mod verification;

use crate::platform::capability::CapabilityGraph;
use crate::platform::control::error::ExecutionError;
use crate::platform::control::event::ControlEventStream;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::permission::{PermissionManager, PermissionRequest};
use crate::platform::control::pipeline::ControlPipeline;

/// Result of a control action execution.
///
/// All outcomes are structured. No stringly-typed errors.
#[derive(Debug, Clone)]
pub enum ControlResult {
    Ok(ControlResultPayload),
    Denied(DenialReason),
    Error(ExecutionError),
    Composite {
        results: Vec<ControlResult>,
        success: bool,
    },
}

/// Successful result payload.
#[derive(Debug, Clone)]
pub struct ControlResultPayload {
    pub output: String,
    pub control_event_id: String,
    pub tool_results: Vec<String>,
}

/// Why an action was denied.
#[derive(Debug, Clone)]
pub enum DenialReason {
    PermissionNotGranted(String),
    PermissionExpired(String),
    IntentNotRecognized(String),
    SurfaceNotAvailable(String),
    ToolExecutionFailed(String),
}

/// Source of a control intent.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlSource {
    Cli,
    Ui,
    Api,
    ExternalClient,
}

/// The central Control Layer coordinator.
///
/// Holds the capability graph, pipeline, permission store, and event stream.
/// Owned by CompositionRoot — never constructed outside it.
///
/// CONSTRUCTION RULE: Receives all dependencies via constructor.
/// NEVER constructs runtime objects.
#[derive(Debug)]
pub struct ControlLayer {
    capability_graph: CapabilityGraph,
    pipeline: ControlPipeline,
    permission_manager: PermissionManager,
    event_stream: ControlEventStream,
    sequence_counter: u64,
}

impl ControlLayer {
    /// Create a ControlLayer with injected dependencies.
    pub fn new(
        capability_graph: CapabilityGraph,
        pipeline: ControlPipeline,
        permission_manager: PermissionManager,
    ) -> Self {
        ControlLayer {
            capability_graph,
            pipeline,
            permission_manager,
            event_stream: ControlEventStream::new(),
            sequence_counter: 0,
        }
    }

    /// Execute a control intent through the full pipeline.
    ///
    /// Flow (Phase D):
    /// 1. Build TaskGraph from intent (deterministic decomposition)
    /// 2. Validate TaskGraph structure
    /// 3. Execute TaskGraph through pipeline (match → permission → dispatch → event)
    /// 4. Return aggregated ControlResult
    pub fn execute(
        &mut self,
        intent: &ControlIntent,
        source: ControlSource,
        user_id: &str,
        session_id: &str,
    ) -> ControlResult {
        // M6: Entry validation — identity params must be consistent.
        // If a user_id or session_id is provided, the other must also be provided.
        // Empty identities are allowed for backward-compat internal calls.
        if (!user_id.is_empty() && session_id.is_empty())
            || (user_id.is_empty() && !session_id.is_empty())
        {
            return ControlResult::Error(ExecutionError::TaskGraphError {
                reason: format!(
                    "identity params must be both set or both empty: user_id='{}', session_id='{}'",
                    user_id, session_id
                ),
            });
        }

        // Activate debug-build guard — any direct dispatch outside this
        // scope will panic in debug builds.
        #[cfg(debug_assertions)]
        let _guard = ControlLayerGuard::new();

        // Phase 0: Intercept Composite intents — flatten and execute sub-intents
        if let ControlIntent::Composite(composite_intent) = intent {
            return self.execute_composite(composite_intent, source, user_id, session_id);
        }

        // Phase D: Build and execute TaskGraph
        let graph = task_graph::build_task_graph(intent);
        if let Err(e) = task_graph::validate_task_graph(&graph) {
            return ControlResult::Error(ExecutionError::TaskGraphError {
                reason: format!("{:?}", e),
            });
        }

        let tg_result = task_graph::execute_task_graph(
            &graph,
            &self.capability_graph,
            &mut self.permission_manager,
            &self.pipeline,
            &mut self.event_stream,
            source,
            &mut self.sequence_counter,
            user_id,
            session_id,
        );

        // Phase E: emit graph-level outcome event with summary
        let summary = execution_state::build_summary(&tg_result.execution_state);
        let graph_event_id = format!("tg_outcome_{}", self.sequence_counter);
        self.sequence_counter += 1;
        let outcome_desc = format!("{:?}", tg_result.status);
        self.event_stream.record_graph_outcome(
            graph_event_id,
            ControlSource::Api,
            summary,
            outcome_desc,
            user_id.into(),
            session_id.into(),
        );

        // Map TaskGraph result back to ControlResult
        match tg_result.status {
            task_graph::TaskGraphStatus::Completed => {
                let output = tg_result
                    .node_results
                    .iter()
                    .map(|r| r.output.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                let tool_results: Vec<String> = tg_result
                    .node_results
                    .iter()
                    .filter(|r| r.status == task_graph::NodeStatus::Completed)
                    .map(|r| r.output.clone())
                    .collect();
                let event_id = format!("tg_{}", self.sequence_counter);
                self.sequence_counter += 1;
                ControlResult::Ok(ControlResultPayload {
                    output,
                    control_event_id: event_id,
                    tool_results,
                })
            }
            _ => {
                // Find the first failed/denied node for error reporting
                let first_failure = tg_result.node_results.iter().find(|r| {
                    matches!(
                        r.status,
                        task_graph::NodeStatus::Failed(_) | task_graph::NodeStatus::Denied(_)
                    )
                });

                match first_failure {
                    Some(task_graph::NodeExecutionResult {
                        status: task_graph::NodeStatus::Denied(reason), ..
                    }) => ControlResult::Denied(DenialReason::PermissionNotGranted(
                        reason.clone(),
                    )),
                    Some(task_graph::NodeExecutionResult {
                        status: task_graph::NodeStatus::Failed(reason), ..
                    }) if reason == "capability not registered" => {
                        ControlResult::Denied(DenialReason::IntentNotRecognized(
                            format!("{:?}", intent),
                        ))
                    }
                    _ => ControlResult::Error(ExecutionError::TaskGraphExecutionError {
                        reason: match tg_result.status {
                            task_graph::TaskGraphStatus::PartiallyCompleted => {
                                let failed: Vec<_> = tg_result
                                    .node_results
                                    .iter()
                                    .filter(|r| {
                                        matches!(
                                            r.status,
                                            task_graph::NodeStatus::Failed(_)
                                                | task_graph::NodeStatus::Denied(_)
                                        )
                                    })
                                    .collect();
                                format!(
                                    "PartiallyCompleted: {} of {} nodes failed",
                                    failed.len(),
                                    tg_result.node_results.len()
                                )
                            }
                            _ => "all nodes failed".into(),
                        },
                    }),
                }
            }
        }
    }

    /// Request permission for a specific intent.
    pub fn request_permission(
        &mut self,
        intent: &ControlIntent,
    ) -> permission::PermissionResponse {
        let node = match self.capability_graph.match_intent(intent) {
            Some(n) => n,
            None => {
                return permission::PermissionResponse::Denied(
                    "Intent not recognized".into(),
                )
            }
        };
        let resource = Self::extract_resource(intent);
        let perm_request = PermissionRequest {
            action_category: node.id.clone(),
            resource_pattern: resource,
            required_tier: node.required_permission.clone(),
        };
        self.permission_manager.request(&perm_request)
    }

    /// Execute a composite intent by flattening and executing sub-intents sequentially.
    fn execute_composite(
        &mut self,
        composite: &crate::platform::control::intent::CompositeIntent,
        source: ControlSource,
        user_id: &str,
        session_id: &str,
    ) -> ControlResult {
        use crate::platform::control::intent::CompositeIntent;
        let intents = match composite {
            CompositeIntent::Batch(intents) | CompositeIntent::Sequential(intents) => {
                intents.clone()
            }
            CompositeIntent::Conditional {
                if_intent: _,
                then_intent,
                else_intent,
            } => {
                let mut result = vec![*then_intent.clone()];
                if let Some(e) = else_intent {
                    result.push(*e.clone());
                }
                result
            }
        };

        let mut results = Vec::new();
        let mut overall_success = true;

        for intent in &intents {
            let result = self.execute(intent, source.clone(), user_id, session_id);
            let step_success = matches!(result, ControlResult::Ok(_));
            overall_success = overall_success && step_success;
            results.push(result);
        }

        ControlResult::Composite {
            results,
            success: overall_success,
        }
    }

    /// Grant a previously requested permission.
    pub fn grant_permission(&mut self, request_id: &str) {
        self.permission_manager.grant(request_id);
    }

    /// Deny a previously requested permission.
    pub fn deny_permission(&mut self, request_id: &str) {
        self.permission_manager.deny(request_id);
    }

    pub fn event_stream(&self) -> &ControlEventStream {
        &self.event_stream
    }

    /// Access the permission manager.
    pub fn permission_manager(&self) -> &PermissionManager {
        &self.permission_manager
    }

    /// Access the capability graph.
    pub fn capability_graph(&self) -> &CapabilityGraph {
        &self.capability_graph
    }

    // ── Helpers ──────────────────────────────────────────────────

    /// Extract a resource identifier from an intent for permission matching.
    fn extract_resource(intent: &ControlIntent) -> String {
        match intent {
            ControlIntent::FileRead { path } => path.clone(),
            ControlIntent::FileWrite { path, .. } => path.clone(),
            ControlIntent::FileListDirectory { path } => path.clone(),
            ControlIntent::FileCreateDirectory { path } => path.clone(),
            ControlIntent::FileMove { source, .. } => source.clone(),
            ControlIntent::FileDelete { path } => path.clone(),
            ControlIntent::FileSearch { root_path, .. } => {
                root_path.clone().unwrap_or_else(|| "*".into())
            }
            ControlIntent::LaunchApplication { bundle_id, .. } => bundle_id.clone(),
            ControlIntent::QuitApplication { bundle_id } => bundle_id.clone(),
            ControlIntent::CheckApplicationInstalled { bundle_id } => bundle_id.clone(),
            ControlIntent::ListRunningApplications => "*".into(),
            ControlIntent::GetStorageUsage
            | ControlIntent::GetMemoryPressure
            | ControlIntent::GetBatteryHealth
            | ControlIntent::GetCPUUsage
            | ControlIntent::GetSystemUptime
            | ControlIntent::GetInstalledApplicationsInventory
            | ControlIntent::GetDiskHealth => "system".into(),
            ControlIntent::BrowserAction { url, .. } => url.clone(),
            ControlIntent::WindowAction { target, .. } => target.clone(),
            _ => "*".into(),
        }
    }

    /// Build tool arguments string from intent.
    #[allow(dead_code)]
    fn build_tool_args(intent: &ControlIntent) -> String {
        match intent {
            ControlIntent::FileRead { path } => path.clone(),
            ControlIntent::FileWrite { path, content } => {
                format!("{}:{}", path, content)
            }
            ControlIntent::FileListDirectory { path } => path.clone(),
            ControlIntent::FileCreateDirectory { path } => path.clone(),
            ControlIntent::FileMove {
                source,
                destination,
            } => format!("{} -> {}", source, destination),
            ControlIntent::FileDelete { path } => path.clone(),
            ControlIntent::FileSearch { query, root_path } => {
                root_path
                    .clone()
                    .map(|p| format!("{}:{}", query, p))
                    .unwrap_or_else(|| query.clone())
            }
            ControlIntent::LaunchApplication {
                bundle_id,
                args,
            } => {
                if args.is_empty() {
                    bundle_id.clone()
                } else {
                    format!("{} {}", bundle_id, args.join(" "))
                }
            }
            ControlIntent::BrowserAction { action, url } => {
                let desc = match action {
                    crate::platform::control::intent::BrowserAction::Navigate => "navigate",
                    crate::platform::control::intent::BrowserAction::Click { .. } => "click",
                    crate::platform::control::intent::BrowserAction::Extract { .. } => "extract",
                    crate::platform::control::intent::BrowserAction::Fill { .. } => "fill",
                };
                format!("{} {}", desc, url)
            }
            ControlIntent::WindowAction { action, target } => {
                let desc = match action {
                    crate::platform::control::intent::WindowAction::Focus => "focus",
                    crate::platform::control::intent::WindowAction::Minimize => "minimize",
                    crate::platform::control::intent::WindowAction::Close => "close",
                    crate::platform::control::intent::WindowAction::Resize { .. } => "resize",
                    crate::platform::control::intent::WindowAction::Screenshot => "screenshot",
                };
                format!("{} {}", desc, target)
            }
            ControlIntent::SystemDiagnostics { category } => format!("{:?}", category),
            ControlIntent::CompatibilityCheck {
                application,
                system_version,
            } => format!("{} vs {}", application, system_version),
            ControlIntent::PerformanceSummary { scope } => format!("{:?}", scope),
            ControlIntent::QuitApplication { bundle_id } => bundle_id.clone(),
            ControlIntent::ListRunningApplications => String::new(),
            ControlIntent::CheckApplicationInstalled { bundle_id } => bundle_id.clone(),
            ControlIntent::ResourceAwareness { resource } => format!("{:?}", resource),
            ControlIntent::GetStorageUsage => String::new(),
            ControlIntent::GetMemoryPressure => String::new(),
            ControlIntent::GetBatteryHealth => String::new(),
            ControlIntent::GetCPUUsage => String::new(),
            ControlIntent::GetSystemUptime => String::new(),
            ControlIntent::GetInstalledApplicationsInventory => String::new(),
            ControlIntent::GetDiskHealth => String::new(),
            ControlIntent::MultiStepTask { .. } => String::new(),
            ControlIntent::ChainedToolExecution { .. } => String::new(),
            ControlIntent::StructuredTaskGraph { .. } => String::new(),
            ControlIntent::Composite(_) => String::new(),
            ControlIntent::Distributed(_) => String::new(),
        }
    }
}

// ── Debug-build runtime enforcement guard ─────────────────────────

/// Set to true by ControlLayerGuard when executing inside ControlLayer::execute().
/// Checked by ControlPipeline::dispatch() to catch bypasses in debug builds.
#[cfg(debug_assertions)]
use std::cell::Cell;
#[cfg(debug_assertions)]
thread_local! {
    static CONTROL_LAYER_GUARD: Cell<bool> = const { Cell::new(false) };
}

/// RAII guard that marks the current thread as inside ControlLayer execution.
/// Panics if dispatch() is called without this guard being active.
#[cfg(debug_assertions)]
pub struct ControlLayerGuard;

#[cfg(debug_assertions)]
impl ControlLayerGuard {
    pub fn new() -> Self {
        CONTROL_LAYER_GUARD.with(|g| g.set(true));
        ControlLayerGuard
    }
}

#[cfg(debug_assertions)]
impl Drop for ControlLayerGuard {
    fn drop(&mut self) {
        CONTROL_LAYER_GUARD.with(|g| g.set(false));
    }
}

/// Returns true if the current thread is executing inside ControlLayer.
#[cfg(debug_assertions)]
pub fn is_control_layer_active() -> bool {
    CONTROL_LAYER_GUARD.with(|g| g.get())
}

#[cfg(not(debug_assertions))]
pub fn is_control_layer_active() -> bool {
    true // skip check in release builds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::control::permission::PermissionTier;
    use crate::platform::execution_graph::tools::build_d1_executor;

    fn build_test_control_layer() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let pipeline = ControlPipeline::new(build_d1_executor());
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    fn grant_readonly(perm_mgr: &mut PermissionManager, resource: &str) {
        let req = PermissionRequest {
            action_category: "test".into(),
            resource_pattern: resource.into(),
            required_tier: PermissionTier::ReadOnly,
        };
        match perm_mgr.request(&req) {
            crate::platform::control::permission::PermissionResponse::Pending { request_id, .. } => {
                perm_mgr.grant(&request_id);
            }
            _ => {}
        }
    }

    #[test]
    fn test_d1_control_layer_readonly_capability_can_execute() {
        let mut layer = build_test_control_layer();
        grant_readonly(&mut layer.permission_manager, "/tmp/test.txt");

        let intent = ControlIntent::FileRead {
            path: "/tmp/test.txt".into(),
        };
        let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        // File doesn't exist, so it should fail, but NOT be denied
        match result {
            ControlResult::Denied(reason) => panic!("unexpected denial: {:?}", reason),
            ControlResult::Error(_) => panic!("unexpected error"),
            ControlResult::Ok(payload) => {
                assert!(!payload.output.is_empty());
                // tool_results should be populated
                assert!(!payload.tool_results.is_empty());
            }
            _ => {} // Composite or other variants not expected in D1 tests
        }
    }

    #[test]
    fn test_d1_control_layer_readonly_without_permission_still_passes() {
        // ReadOnly is auto-granted — no explicit permission needed
        let mut layer = build_test_control_layer();
        let intent = ControlIntent::FileRead {
            path: "/tmp/nonexistent_test_file.txt".into(),
        };
        let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        // Should not be denied (ReadOnly auto-grants)
        match result {
            ControlResult::Denied(reason) => panic!("ReadOnly should be auto-granted: {:?}", reason),
            _ => {}
        }
    }

    #[test]
    fn test_d1_control_layer_user_confirmed_without_permission_is_denied() {
        let mut layer = build_test_control_layer();
        let intent = ControlIntent::FileDelete {
            path: "/tmp/test.txt".into(),
        };
        let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Denied(_) => {} // expected
            _ => panic!("UserConfirmed without permission should be denied"),
        }
    }

    #[test]
    fn test_d1_control_layer_unrecognized_intent_not_recognized() {
        let mut layer = build_test_control_layer();
        // Use an intent that no longer has an entry in the capability graph.
        // The intent tag still maps to a string, but no CapabilityNode exists.
        let unknown = ControlIntent::SystemDiagnostics {
            category: crate::platform::control::intent::DiagCategory::All,
        };
        match layer.execute(&unknown, ControlSource::Cli, "test_user", "test_session") {
            ControlResult::Denied(DenialReason::IntentNotRecognized(_)) => {} // expected
            _ => panic!("SystemDiagnostics has no CapabilityNode and should be unrecognized"),
        }
    }

    #[test]
    fn test_d1_control_layer_events_emitted_for_file_read() {
        let mut layer = build_test_control_layer();
        grant_readonly(&mut layer.permission_manager, "/tmp/events_test.txt");

        let intent = ControlIntent::FileRead {
            path: "/tmp/events_test.txt".into(),
        };
        let _ = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        assert!(layer.event_stream.event_count() > 0);
    }

    #[test]
    fn test_d1_control_layer_events_emitted_for_denied_operation() {
        let mut layer = build_test_control_layer();
        let intent = ControlIntent::FileDelete {
            path: "/tmp/denied_test.txt".into(),
        };
        let _ = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        assert!(layer.event_stream.event_count() > 0);
    }

    #[test]
    fn test_d1_all_six_intents_match_through_control_layer() {
        use crate::platform::control::permission::PermissionTier::*;
        let graph = build_standard_capability_graph();
        let intents_with_perms: Vec<(ControlIntent, PermissionTier)> = vec![
            (ControlIntent::FileRead { path: "/a".into() }, ReadOnly),
            (ControlIntent::FileWrite { path: "/b".into(), content: "c".into() }, UserConfirmed),
            (ControlIntent::FileListDirectory { path: "/tmp".into() }, ReadOnly),
            (ControlIntent::FileCreateDirectory { path: "/tmp/d".into() }, UserConfirmed),
            (ControlIntent::FileMove { source: "/e".into(), destination: "/f".into() }, UserConfirmed),
            (ControlIntent::FileDelete { path: "/g".into() }, UserConfirmed),
        ];

        for (intent, expected_tier) in &intents_with_perms {
            let node = graph.match_intent(intent)
                .unwrap_or_else(|| panic!("intent {:?} should match", intent));
            assert_eq!(
                node.required_permission,
                *expected_tier,
                "intent {:?} expected tier {:?} but got {:?}",
                intent, expected_tier, node.required_permission
            );
        }
    }

    // ── D3 Control Layer Integration Tests ────────────────────────

    #[test]
    fn test_d3_all_seven_intents_match_through_control_layer() {
        use crate::platform::control::permission::PermissionTier::*;
        let graph = build_standard_capability_graph();
        let intents_with_perms: Vec<(ControlIntent, PermissionTier)> = vec![
            (ControlIntent::GetCPUUsage, ReadOnly),
            (ControlIntent::GetMemoryPressure, ReadOnly),
            (ControlIntent::GetBatteryHealth, ReadOnly),
            (ControlIntent::GetStorageUsage, ReadOnly),
            (ControlIntent::GetSystemUptime, ReadOnly),
            (ControlIntent::GetInstalledApplicationsInventory, ReadOnly),
            (ControlIntent::GetDiskHealth, ReadOnly),
        ];

        for (intent, expected_tier) in &intents_with_perms {
            let node = graph.match_intent(intent)
                .unwrap_or_else(|| panic!("D3 intent {:?} should match", intent));
            assert_eq!(
                node.required_permission,
                *expected_tier,
                "D3 intent {:?} expected tier {:?} but got {:?}",
                intent, expected_tier, node.required_permission
            );
        }
    }

    #[test]
    fn test_d3_control_layer_readonly_auto_grants() {
        let mut layer = build_test_control_layer();
        let d3_intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetBatteryHealth,
            ControlIntent::GetStorageUsage,
            ControlIntent::GetSystemUptime,
            ControlIntent::GetInstalledApplicationsInventory,
            ControlIntent::GetDiskHealth,
        ];

        for intent in d3_intents {
            let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
            // ReadOnly should auto-grant — never Denied
            match result {
                ControlResult::Denied(reason) => {
                    panic!("D3 ReadOnly intent {:?} should not be denied: {:?}", intent, reason);
                }
                _ => {} // Ok or Error is acceptable (system commands may fail)
            }
        }
    }

    #[test]
    fn test_d3_control_layer_events_emitted() {
        let mut layer = build_test_control_layer();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetSystemUptime,
        ];
        for intent in intents {
            let _ = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");
        }
        assert!(layer.event_stream.event_count() > 0);
    }

    #[test]
    fn test_d3_deterministic_matching_100_runs() {
        let graph = build_standard_capability_graph();
        let d3_intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetBatteryHealth,
            ControlIntent::GetStorageUsage,
            ControlIntent::GetSystemUptime,
            ControlIntent::GetInstalledApplicationsInventory,
            ControlIntent::GetDiskHealth,
        ];

        for _ in 0..100 {
            for intent in &d3_intents {
                let first = graph.match_intent(intent);
                let second = graph.match_intent(intent);
                assert_eq!(
                    first.as_ref().map(|m| m.tool_contract.tool_name.clone()),
                    second.as_ref().map(|m| m.tool_contract.tool_name.clone())
                );
            }
        }
    }
}
