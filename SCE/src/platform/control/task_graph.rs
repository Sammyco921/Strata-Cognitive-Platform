//! # Task Graph Execution Layer — Phase D
//!
//! Converts a single validated ControlIntent into a deterministic,
//! structured, multi-step execution plan.
//!
//! ## Core Principle
//!
//! A deterministic intermediate representation between intent and execution:
//! the TaskGraph. This is NEVER a second execution system — only a structured
//! plan that feeds the existing kernel.
//!
//! ## Constraints
//!
//! - NO autonomy, NO agent looping, NO background execution
//! - NO LLM inside graph builder
//! - NO direct tool execution from graph layer
//! - NO skipping ControlLayer pipeline
//! - Same intent → ALWAYS identical TaskGraph

use crate::platform::capability::CapabilityGraph;
use crate::platform::control::error::ExecutionError;
use crate::platform::control::event::ControlEventStream;
use crate::platform::control::event::PhaseTrace;
use crate::platform::control::execution_state::{
    self, build_checkpoint, new_execution_state, ExecutionState, NodeFailureRecord,
};
use crate::platform::control::intent::{ControlIntent, ToolSpec};
use crate::platform::control::permission::{PermissionManager, PermissionRequest};
use crate::platform::control::pipeline::ControlPipeline;
use crate::platform::control::ControlSource;
use crate::platform::execution_graph::tools::ToolExecutor;

use std::collections::{BTreeMap, HashMap};

// ── Data Structures ─────────────────────────────────────────────

/// Unique ID for a task graph.
pub type GraphId = String;

/// Unique ID for a node within a task graph.
pub type NodeId = String;

/// A fully deterministic expansion of a ControlIntent into executable steps.
#[derive(Debug, Clone)]
pub struct TaskGraph {
    pub graph_id: GraphId,
    pub root_intent: ControlIntent,
    pub nodes: Vec<TaskNode>,
    pub edges: Vec<TaskEdge>,
    pub status: TaskGraphStatus,
}

/// A single executable unit within a TaskGraph.
#[derive(Debug, Clone)]
pub struct TaskNode {
    pub node_id: NodeId,
    pub intent: ControlIntent,
    pub dependencies: Vec<NodeId>,
}

/// A directed edge between two TaskNodes.
#[derive(Debug, Clone)]
pub struct TaskEdge {
    pub from: NodeId,
    pub to: NodeId,
}

/// Lifecycle status of a TaskGraph.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskGraphStatus {
    Created,
    Running,
    Completed,
    Failed,
    PartiallyCompleted,
}

/// Errors produced during TaskGraph validation.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskGraphError {
    CycleDetected { node_id: NodeId },
    MissingDependency { node_id: NodeId, missing: NodeId },
    EmptyGraph,
    InvalidIntent { node_id: NodeId, reason: String },
}

/// Result of executing a complete TaskGraph.
#[derive(Debug, Clone)]
pub struct TaskGraphResult {
    pub graph_id: GraphId,
    pub status: TaskGraphStatus,
    pub node_results: Vec<NodeExecutionResult>,
    pub execution_state: ExecutionState,
}

/// Result of executing a single TaskNode.
#[derive(Debug, Clone)]
pub struct NodeExecutionResult {
    pub node_id: NodeId,
    pub intent: ControlIntent,
    pub status: NodeStatus,
    pub output: String,
}

/// Status of a single node execution.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeStatus {
    Pending,
    Running,
    Completed,
    Skipped,
    Failed(String),
    Denied(String),
}

// ── Graph Building ──────────────────────────────────────────────

/// Build a deterministic TaskGraph from a single ControlIntent.
///
/// ## Rules
/// - PURE: no IO, no tool calls, no ControlLayer access
/// - Deterministic: same intent → identical graph every time
/// - No validation: structural checks happen in validate_task_graph()
pub fn build_task_graph(intent: &ControlIntent) -> TaskGraph {
    let graph_id = format!("tg_{:x}", simple_hash(intent));
    let node_id_counter: std::cell::Cell<u64> = std::cell::Cell::new(0);
    let mut next_id = || {
        let id = node_id_counter.get();
        node_id_counter.set(id + 1);
        format!("n{}", id)
    };

    match intent {
        // ── Multi-step: decompose steps into sequential graph ──
        ControlIntent::MultiStepTask { steps } if !steps.is_empty() => {
            build_from_steps(steps, &graph_id, &mut next_id)
        }

        // ── Chained execution: sequential with context passing ──
        ControlIntent::ChainedToolExecution { chain } if !chain.is_empty() => {
            build_from_chain(chain, &graph_id, &mut next_id)
        }

        // ── StructuredTaskGraph: direct conversion ──
        ControlIntent::StructuredTaskGraph { graph } => {
            convert_from_structured(graph, &graph_id)
        }

        // ── All other intents (including empty multi-step/chain): single node ──
        _ => {
            let node_id = next_id();
            let node = TaskNode {
                node_id: node_id.clone(),
                intent: intent.clone(),
                dependencies: vec![],
            };
            TaskGraph {
                graph_id,
                root_intent: intent.clone(),
                nodes: vec![node],
                edges: vec![],
                status: TaskGraphStatus::Created,
            }
        }
    }
}

fn build_from_steps(
    steps: &[ControlIntent],
    graph_id: &str,
    next_id: &mut impl FnMut() -> String,
) -> TaskGraph {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut prev_id: Option<String> = None;

    for step in steps {
        let node_id = next_id();
        nodes.push(TaskNode {
            node_id: node_id.clone(),
            intent: step.clone(),
            dependencies: prev_id.clone().into_iter().collect(),
        });
        if let Some(ref p) = prev_id {
            edges.push(TaskEdge {
                from: p.clone(),
                to: node_id.clone(),
            });
        }
        prev_id = Some(node_id);
    }

    TaskGraph {
        graph_id: graph_id.to_string(),
        root_intent: ControlIntent::MultiStepTask {
            steps: steps.to_vec(),
        },
        nodes,
        edges,
        status: TaskGraphStatus::Created,
    }
}

fn build_from_chain(
    chain: &[ToolSpec],
    graph_id: &str,
    next_id: &mut impl FnMut() -> String,
) -> TaskGraph {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut prev_id: Option<String> = None;

    for spec in chain {
        let node_id = next_id();
        let intent = ControlIntent::ChainedToolExecution {
            chain: vec![spec.clone()],
        };
        nodes.push(TaskNode {
            node_id: node_id.clone(),
            intent,
            dependencies: prev_id.clone().into_iter().collect(),
        });
        if let Some(ref p) = prev_id {
            edges.push(TaskEdge {
                from: p.clone(),
                to: node_id.clone(),
            });
        }
        prev_id = Some(node_id);
    }

    TaskGraph {
        graph_id: graph_id.to_string(),
        root_intent: ControlIntent::ChainedToolExecution {
            chain: chain.to_vec(),
        },
        nodes,
        edges,
        status: TaskGraphStatus::Created,
    }
}

fn convert_from_structured(
    graph: &crate::platform::control::intent::TaskGraph,
    graph_id: &str,
) -> TaskGraph {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut id_map = BTreeMap::new();

    for (i, node) in graph.nodes.iter().enumerate() {
        let node_id = format!("s{}", i);
        id_map.insert(node.id.clone(), node_id.clone());
        nodes.push(TaskNode {
            node_id: node_id.clone(),
            intent: *node.intent.clone(),
            dependencies: vec![],
        });
    }

    for (from, to) in &graph.edges {
        if let (Some(from_id), Some(to_id)) = (id_map.get(from), id_map.get(to)) {
            edges.push(TaskEdge {
                from: from_id.clone(),
                to: to_id.clone(),
            });
            // Set dependency on target node
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == *to_id) {
                n.dependencies.push(from_id.clone());
            }
        }
    }

    TaskGraph {
        graph_id: graph_id.to_string(),
        root_intent: ControlIntent::StructuredTaskGraph {
            graph: graph.clone(),
        },
        nodes,
        edges,
        status: TaskGraphStatus::Created,
    }
}

/// Simple deterministic hash for graph ID generation.
fn simple_hash(intent: &ControlIntent) -> u64 {
    use std::hash::{Hash, Hasher};
    let debug_str = format!("{:?}", intent);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    debug_str.hash(&mut hasher);
    hasher.finish()
}

// ── Validation ──────────────────────────────────────────────────

/// Validate a TaskGraph before execution.
///
/// Checks:
/// - No cycles
/// - All dependencies reference existing nodes
/// - Graph is non-empty
pub fn validate_task_graph(graph: &TaskGraph) -> Result<(), TaskGraphError> {
    if graph.nodes.is_empty() {
        return Err(TaskGraphError::EmptyGraph);
    }

    // Build set of valid node IDs
    let valid_ids: std::collections::HashSet<&str> =
        graph.nodes.iter().map(|n| n.node_id.as_str()).collect();

    // Check all dependencies exist
    for node in &graph.nodes {
        for dep in &node.dependencies {
            if !valid_ids.contains(dep.as_str()) {
                return Err(TaskGraphError::MissingDependency {
                    node_id: node.node_id.clone(),
                    missing: dep.clone(),
                });
            }
        }
    }

    // Check for cycles via DFS
    let adj: BTreeMap<&str, Vec<&str>> = graph
        .nodes
        .iter()
        .map(|n| {
            (
                n.node_id.as_str(),
                n.dependencies.iter().map(|d| d.as_str()).collect(),
            )
        })
        .collect();

    let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut in_stack: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for start in valid_ids {
        if has_cycle(start, &adj, &mut visited, &mut in_stack) {
            return Err(TaskGraphError::CycleDetected {
                node_id: start.to_string(),
            });
        }
    }

    Ok(())
}

/// Strict TaskGraph validation (Phase F).
///
/// In addition to all checks from validate_task_graph():
/// - No duplicate node IDs
/// - All nodes reachable from at least one root
/// - All intents resolvable in CapabilityGraph
///
/// FAILS FAST: returns all errors, does not allow partial execution.
pub fn validate_task_graph_strict(
    graph: &TaskGraph,
    capability_graph: &CapabilityGraph,
) -> Result<(), Vec<TaskGraphError>> {
    let mut errors: Vec<TaskGraphError> = Vec::new();

    // Check non-empty
    if graph.nodes.is_empty() {
        errors.push(TaskGraphError::EmptyGraph);
        return Err(errors);
    }

    let valid_ids: std::collections::HashSet<&str> =
        graph.nodes.iter().map(|n| n.node_id.as_str()).collect();
    let mut id_counts: HashMap<&str, usize> = HashMap::new();

    for node in &graph.nodes {
        // Check duplicate IDs
        let count = id_counts.entry(node.node_id.as_str()).or_insert(0);
        *count += 1;
        if *count > 1 {
            errors.push(TaskGraphError::InvalidIntent {
                node_id: node.node_id.clone(),
                reason: format!("duplicate node id: {}", node.node_id),
            });
        }

        // Check all dependencies exist
        for dep in &node.dependencies {
            if !valid_ids.contains(dep.as_str()) {
                errors.push(TaskGraphError::MissingDependency {
                    node_id: node.node_id.clone(),
                    missing: dep.clone(),
                });
            }
        }

        // Check intent resolvable in CapabilityGraph
        if capability_graph.match_intent(&node.intent).is_none() {
            errors.push(TaskGraphError::InvalidIntent {
                node_id: node.node_id.clone(),
                reason: format!("intent {:?} has no matching CapabilityNode", node.intent),
            });
        }
    }

    // Check for cycles
    let adj: BTreeMap<&str, Vec<&str>> = graph
        .nodes
        .iter()
        .map(|n| {
            (
                n.node_id.as_str(),
                n.dependencies.iter().map(|d| d.as_str()).collect(),
            )
        })
        .collect();

    let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut in_stack: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for start in &valid_ids {
        if has_cycle(start, &adj, &mut visited, &mut in_stack) {
            errors.push(TaskGraphError::CycleDetected {
                node_id: start.to_string(),
            });
        }
    }

    // Check reachability: every node must be reachable from at least one root
    // Root = node with no dependencies
    let roots: std::collections::HashSet<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.dependencies.is_empty())
        .map(|n| n.node_id.as_str())
        .collect();

    if !roots.is_empty() {
        for node in &graph.nodes {
            if !roots.contains(node.node_id.as_str()) {
                // Follow deps to see if it's reachable
                if !is_reachable_from_roots(&node.node_id, &graph, &roots) {
                    errors.push(TaskGraphError::InvalidIntent {
                        node_id: node.node_id.clone(),
                        reason: "node not reachable from any root".into(),
                    });
                }
            }
        }
    }

    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Check if a node is reachable from any root node via dependency edges.
fn is_reachable_from_roots(
    node_id: &str,
    graph: &TaskGraph,
    roots: &std::collections::HashSet<&str>,
) -> bool {
    // Build reverse adjacency: node -> nodes that depend on it
    let mut reverse_adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in &graph.nodes {
        for dep in &node.dependencies {
            reverse_adj.entry(dep.as_str()).or_default().push(&node.node_id);
        }
    }

    // BFS from roots
    let mut reachable: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut queue: Vec<&str> = roots.iter().copied().collect();
    while let Some(current) = queue.pop() {
        if reachable.insert(current) {
            if let Some(children) = reverse_adj.get(current) {
                for child in children {
                    queue.push(child);
                }
            }
        }
    }

    reachable.contains(node_id)
}

fn has_cycle<'a>(
    node: &'a str,
    adj: &BTreeMap<&'a str, Vec<&'a str>>,
    visited: &mut std::collections::HashSet<&'a str>,
    in_stack: &mut std::collections::HashSet<&'a str>,
) -> bool {
    if in_stack.contains(node) {
        return true;
    }
    if visited.contains(node) {
        return false;
    }
    visited.insert(node);
    in_stack.insert(node);
    if let Some(deps) = adj.get(node) {
        for dep in deps {
            if has_cycle(dep, adj, visited, in_stack) {
                return true;
            }
        }
    }
    in_stack.remove(node);
    false
}

// ── Execution ───────────────────────────────────────────────────

/// Execute a validated TaskGraph through the ControlLayer pipeline.
///
/// Each node executes independently through:
///   CapabilityGraph → PermissionManager → ControlPipeline → EventStream
///
/// No node bypasses the pipeline. Phase C invariant preserved.
pub fn execute_task_graph(
    graph: &TaskGraph,
    capability_graph: &CapabilityGraph,
    permission_manager: &mut PermissionManager,
    pipeline: &ControlPipeline,
    event_stream: &mut ControlEventStream,
    source: ControlSource,
    sequence_counter: &mut u64,
    user_id: &str,
    session_id: &str,
) -> TaskGraphResult {
    let mut node_results: Vec<NodeExecutionResult> = Vec::new();
    let mut completed: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut failed: std::collections::HashSet<String> = std::collections::HashSet::new();

    // Phase E: Create execution state
    let node_list: Vec<(NodeId, ControlIntent)> = graph
        .nodes
        .iter()
        .map(|n| (n.node_id.clone(), n.intent.clone()))
        .collect();
    let mut exec_state = new_execution_state(&graph.graph_id, &node_list);

    // Topological layers for deterministic execution order
    let layers = topological_layers(graph);

    for layer in &layers {
        for node_id in layer {
            // Find the node in our graph
            let node = match graph.nodes.iter().find(|n| n.node_id == *node_id) {
                Some(n) => n,
                None => {
                    // Phase E: mark failed
                    let _ = execution_state::mark_failed(
                        &mut exec_state, node_id, *sequence_counter,
                        "node not found in graph".into(),
                    );
                    node_results.push(NodeExecutionResult {
                        node_id: node_id.clone(),
                        intent: ControlIntent::GetCPUUsage, // fallback
                        status: NodeStatus::Failed("node not found in graph".into()),
                        output: String::new(),
                    });
                    continue;
                }
            };

            // Check if any dependency failed → skip this node
            let dep_failed = node.dependencies.iter().any(|d| failed.contains(d));
            if dep_failed {
                // Phase E: mark skipped
                let _ = execution_state::mark_skipped(&mut exec_state, &node.node_id);
                node_results.push(NodeExecutionResult {
                    node_id: node.node_id.clone(),
                    intent: node.intent.clone(),
                    status: NodeStatus::Skipped,
                    output: String::new(),
                });
                // Mark as failed so downstream deps are also skipped
                failed.insert(node.node_id.clone());
                continue;
            }

            // Phase E: mark Running
            let seq = *sequence_counter;
            *sequence_counter += 1;
            if let Err(e) = execution_state::mark_running(&mut exec_state, &node.node_id, seq) {
                node_results.push(NodeExecutionResult {
                    node_id: node.node_id.clone(),
                    intent: node.intent.clone(),
                    status: NodeStatus::Failed(format!("state error: {}", e)),
                    output: String::new(),
                });
                failed.insert(node.node_id.clone());
                continue;
            }

            // Record start event
            let node_event_id = format!("{}_n{}", graph.graph_id, node.node_id);

            // Match intent to capability
            let capability = match capability_graph.match_intent(&node.intent) {
                Some(c) => c,
                None => {
                    let reason = "capability not registered";
                    let _ = execution_state::mark_failed(
                        &mut exec_state, &node.node_id, *sequence_counter, reason.into(),
                    );
                    // Phase E: record failure detail
                    exec_state.failures.push(NodeFailureRecord {
                        node_id: node.node_id.clone(),
                        intent: node.intent.clone(),
                        error: ExecutionError::TaskGraphExecutionError {
                            reason: reason.into(),
                        },
                        dependency_status: node
                            .dependencies
                            .iter()
                            .map(|d| {
                                if completed.contains(d) {
                                    "completed".into()
                                } else if failed.contains(d) {
                                    "failed".into()
                                } else {
                                    "unknown".into()
                                }
                            })
                            .collect(),
                    });
                    let result = NodeExecutionResult {
                        node_id: node.node_id.clone(),
                        intent: node.intent.clone(),
                        status: NodeStatus::Failed(reason.into()),
                        output: String::new(),
                    };
                    node_results.push(result);
                    failed.insert(node.node_id.clone());
                    continue;
                }
            };

            // Check permission
            let resource = extract_resource(&node.intent);
            let perm_request = PermissionRequest {
                action_category: capability.id.clone(),
                resource_pattern: resource.clone(),
                required_tier: capability.required_permission.clone(),
            };

            match permission_manager.check(&perm_request) {
                Ok(perm_state) => {
                    // Dispatch via pipeline
                    let tool_args = build_tool_args(&node.intent);
                    let pipeline_result = pipeline.execute(
                        &node.intent,
                        &capability.tool_contract.tool_name,
                        &tool_args,
                        &perm_state,
                        event_stream,
                    );

                    // Record node-level event
                    let seq = *sequence_counter;
                    *sequence_counter += 1;
                    let phase_trace = PhaseTrace {
                        capability_id: Some(capability.id.clone()),
                        permission_outcome: String::new(),
                        tool_name: Some(capability.tool_contract.tool_name.clone()),
                        parent_event_id: None,
                    };
                    if pipeline_result.success {
                        event_stream.record_with_trace(
                            node_event_id,
                            source.clone(),
                            node.intent.clone(),
                            perm_state,
                            pipeline_result.tool_results.clone(),
                            pipeline_result.output.clone(),
                            phase_trace,
                            user_id.into(),
                            session_id.into(),
                        );
                    } else {
                        // Phase F: tool reported failure — still record as completed execution
                        // (the tool ran; the operation it performed failed)
                        event_stream.record_with_trace(
                            node_event_id,
                            source.clone(),
                            node.intent.clone(),
                            perm_state,
                            pipeline_result.tool_results.clone(),
                            pipeline_result.output.clone(),
                            phase_trace,
                            user_id.into(),
                            session_id.into(),
                        );
                    }

                    // Phase E: mark Completed
                    let _ = execution_state::mark_completed(&mut exec_state, &node.node_id, seq);

                    node_results.push(NodeExecutionResult {
                        node_id: node.node_id.clone(),
                        intent: node.intent.clone(),
                        status: NodeStatus::Completed,
                        output: pipeline_result.output,
                    });
                    completed.insert(node.node_id.clone());
                }
                Err(denial) => {
                    let seq = *sequence_counter;
                    *sequence_counter += 1;
                    let denial_trace = PhaseTrace {
                        capability_id: Some(capability.id.clone()),
                        permission_outcome: format!("{:?}", denial),
                        tool_name: Some(capability.tool_contract.tool_name.clone()),
                        parent_event_id: None,
                    };
                    event_stream.record_denial_with_trace(
                        node_event_id,
                        source.clone(),
                        node.intent.clone(),
                        denial.clone(),
                        denial_trace,
                        user_id.into(),
                        session_id.into(),
                    );

                    // Phase E: mark Failed
                    let reason = format!("{:?}", denial);
                    let _ = execution_state::mark_failed(
                        &mut exec_state, &node.node_id, seq, reason.clone(),
                    );

                    // Phase E: record failure detail
                    exec_state.failures.push(NodeFailureRecord {
                        node_id: node.node_id.clone(),
                        intent: node.intent.clone(),
                        error: ExecutionError::PermissionDenied {
                            reason: format!("required={:?} resource={}", capability.required_permission, resource),
                        },
                        dependency_status: node
                            .dependencies
                            .iter()
                            .map(|d| {
                                if completed.contains(d) {
                                    "completed".into()
                                } else if failed.contains(d) {
                                    "failed".into()
                                } else {
                                    "unknown".into()
                                }
                            })
                            .collect(),
                    });

                    node_results.push(NodeExecutionResult {
                        node_id: node.node_id.clone(),
                        intent: node.intent.clone(),
                        status: NodeStatus::Denied(format!("{:?}", denial)),
                        output: String::new(),
                    });
                    failed.insert(node.node_id.clone());
                }
            }
        }
    }

    // Determine overall graph status
    let status = if failed.is_empty() {
        TaskGraphStatus::Completed
    } else if completed.is_empty() {
        TaskGraphStatus::Failed
    } else {
        TaskGraphStatus::PartiallyCompleted
    };

    // Phase E: generate checkpoint
    exec_state.overall_state = status.clone();
    exec_state.checkpoint = Some(build_checkpoint(&exec_state));

    TaskGraphResult {
        graph_id: graph.graph_id.clone(),
        status,
        node_results,
        execution_state: exec_state,
    }
}

/// Compute execution layers via topological sort.
///
/// Layer 0: nodes with no dependencies
/// Layer N: nodes whose dependencies are all in layers 0..N
fn topological_layers(graph: &TaskGraph) -> Vec<Vec<String>> {
    let mut layers: Vec<Vec<String>> = Vec::new();
    let mut scheduled: std::collections::HashSet<String> = std::collections::HashSet::new();

    loop {
        let mut layer: Vec<String> = Vec::new();
        for node in &graph.nodes {
            if scheduled.contains(&node.node_id) {
                continue;
            }
            let deps_satisfied = node
                .dependencies
                .iter()
                .all(|d| scheduled.contains(d));
            if deps_satisfied {
                layer.push(node.node_id.clone());
            }
        }
        if layer.is_empty() {
            break;
        }
        for id in &layer {
            scheduled.insert(id.clone());
        }
        layers.push(layer);
    }

    layers
}

/// Extract resource identifier from an intent (mirrors ControlLayer::extract_resource).
fn extract_resource(intent: &ControlIntent) -> String {
    match intent {
        ControlIntent::FileRead { path }
        | ControlIntent::FileWrite { path, .. }
        | ControlIntent::FileListDirectory { path }
        | ControlIntent::FileCreateDirectory { path }
        | ControlIntent::FileDelete { path } => path.clone(),
        ControlIntent::FileMove { source, .. } => source.clone(),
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

/// Build tool arguments string from intent (mirrors ControlLayer::build_tool_args).
fn build_tool_args(intent: &ControlIntent) -> String {
    match intent {
        ControlIntent::FileRead { path } => path.clone(),
        ControlIntent::FileWrite { path, content } => {
            format!("{}:{}", path, content)
        }
        ControlIntent::FileListDirectory { path } => path.clone(),
        ControlIntent::FileCreateDirectory { path } => path.clone(),
        ControlIntent::FileMove { source, destination } => {
            format!("{} -> {}", source, destination)
        }
        ControlIntent::FileDelete { path } => path.clone(),
        ControlIntent::FileSearch { query, root_path } => root_path
            .clone()
            .map(|p| format!("{}:{}", query, p))
            .unwrap_or_else(|| query.clone()),
        ControlIntent::LaunchApplication { bundle_id, args } => {
            if args.is_empty() {
                bundle_id.clone()
            } else {
                format!("{} {}", bundle_id, args.join(" "))
            }
        }
        ControlIntent::SystemDiagnostics { category } => format!("{:?}", category),
        ControlIntent::CompatibilityCheck { application, system_version } => {
            format!("{} vs {}", application, system_version)
        }
        ControlIntent::PerformanceSummary { scope } => format!("{:?}", scope),
        ControlIntent::QuitApplication { bundle_id } => bundle_id.clone(),
        ControlIntent::ListRunningApplications => String::new(),
        ControlIntent::CheckApplicationInstalled { bundle_id } => bundle_id.clone(),
        ControlIntent::ResourceAwareness { resource } => format!("{:?}", resource),
        ControlIntent::GetStorageUsage
        | ControlIntent::GetMemoryPressure
        | ControlIntent::GetBatteryHealth
        | ControlIntent::GetCPUUsage
        | ControlIntent::GetSystemUptime
        | ControlIntent::GetInstalledApplicationsInventory
        | ControlIntent::GetDiskHealth => String::new(),
        ControlIntent::ChainedToolExecution { chain } => {
            chain.first().map(|s| s.args.clone()).unwrap_or_default()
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
        _ => String::new(),
    }
}

// ── Phase G — Startup Assertion ─────────────────────────────────

/// Validate that every CapabilityNode.tool_name is registered in ToolExecutor.
///
/// Enforces the invariant:
///   Every CapabilityNode.tool_name MUST satisfy ToolExecutor.has_handler(tool_name) == true
///
/// If false, the system must fail at startup or graph validation stage,
/// NOT at runtime execution stage.
///
/// Returns Ok(()) if all capability tool names have registered handlers,
/// or Err with a description of all mismatches found.
pub fn validate_capability_tool_consistency(
    cap_graph: &CapabilityGraph,
    executor: &ToolExecutor,
) -> Result<(), String> {
    let mut errors: Vec<String> = Vec::new();
    for node in cap_graph.all_nodes() {
        let tool_name = &node.tool_contract.tool_name;
        if !executor.has_handler(tool_name) {
            errors.push(format!(
                "Capability node '{}' (id={}) declares tool '{}' but ToolExecutor has no handler for it",
                node.intent_tag.0, node.id, tool_name
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

// ── Tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Build Tests ──

    #[test]
    fn test_single_intent_creates_one_node() {
        let intent = ControlIntent::GetCPUUsage;
        let graph = build_task_graph(&intent);
        assert_eq!(graph.nodes.len(), 1);
        assert_eq!(graph.status, TaskGraphStatus::Created);
    }

    #[test]
    fn test_file_read_creates_one_node() {
        let intent = ControlIntent::FileRead { path: "/tmp/test.txt".into() };
        let graph = build_task_graph(&intent);
        assert_eq!(graph.nodes.len(), 1);
        assert_eq!(graph.nodes[0].intent, intent);
    }

    #[test]
    fn test_multi_step_creates_sequential_nodes() {
        let steps = vec![
            ControlIntent::FileRead { path: "a.txt".into() },
            ControlIntent::FileWrite { path: "b.txt".into(), content: "data".into() },
            ControlIntent::FileDelete { path: "a.txt".into() },
        ];
        let intent = ControlIntent::MultiStepTask { steps: steps.clone() };
        let graph = build_task_graph(&intent);
        assert_eq!(graph.nodes.len(), 3);
        // Each node depends on the previous
        assert!(graph.nodes[0].dependencies.is_empty());
        assert_eq!(graph.nodes[1].dependencies, vec!["n0"]);
        assert_eq!(graph.nodes[2].dependencies, vec!["n1"]);
        assert_eq!(graph.edges.len(), 2);
    }

    #[test]
    fn test_chained_execution_creates_sequential_nodes() {
        let chain = vec![
            ToolSpec { tool_name: "read_file".into(), args: "/tmp/a.txt".into() },
            ToolSpec { tool_name: "write_file".into(), args: "/tmp/b.txt:output".into() },
        ];
        let intent = ControlIntent::ChainedToolExecution { chain: chain.clone() };
        let graph = build_task_graph(&intent);
        assert_eq!(graph.nodes.len(), 2);
        assert!(graph.nodes[0].dependencies.is_empty());
        assert_eq!(graph.nodes[1].dependencies, vec!["n0"]);
    }

    #[test]
    fn test_empty_multi_step_falls_back_to_single_node() {
        let intent = ControlIntent::MultiStepTask { steps: vec![] };
        let graph = build_task_graph(&intent);
        assert_eq!(graph.nodes.len(), 1);
    }

    #[test]
    fn test_build_determinism_100_runs() {
        let steps = vec![
            ControlIntent::FileRead { path: "x.txt".into() },
            ControlIntent::FileWrite { path: "y.txt".into(), content: "z".into() },
        ];
        let intent = ControlIntent::MultiStepTask { steps };
        let first = build_task_graph(&intent);
        for _ in 0..100 {
            let g = build_task_graph(&intent);
            assert_eq!(g.nodes.len(), first.nodes.len());
            for (a, b) in g.nodes.iter().zip(first.nodes.iter()) {
                assert_eq!(a.intent, b.intent);
                assert_eq!(a.dependencies, b.dependencies);
            }
        }
    }

    // ── Validation Tests ──

    #[test]
    fn test_validate_valid_graph() {
        let intent = ControlIntent::GetCPUUsage;
        let graph = build_task_graph(&intent);
        assert!(validate_task_graph(&graph).is_ok());
    }

    #[test]
    fn test_validate_empty_graph() {
        let graph = TaskGraph {
            graph_id: "empty".into(),
            root_intent: ControlIntent::GetCPUUsage,
            nodes: vec![],
            edges: vec![],
            status: TaskGraphStatus::Created,
        };
        assert_eq!(
            validate_task_graph(&graph),
            Err(TaskGraphError::EmptyGraph)
        );
    }

    #[test]
    fn test_validate_cycle_detected() {
        let graph = TaskGraph {
            graph_id: "cycle".into(),
            root_intent: ControlIntent::GetCPUUsage,
            nodes: vec![
                TaskNode {
                    node_id: "a".into(),
                    intent: ControlIntent::GetCPUUsage,
                    dependencies: vec!["b".into()],
                },
                TaskNode {
                    node_id: "b".into(),
                    intent: ControlIntent::GetMemoryPressure,
                    dependencies: vec!["a".into()],
                },
            ],
            edges: vec![],
            status: TaskGraphStatus::Created,
        };
        assert!(matches!(
            validate_task_graph(&graph),
            Err(TaskGraphError::CycleDetected { .. })
        ));
    }

    #[test]
    fn test_validate_missing_dependency() {
        let graph = TaskGraph {
            graph_id: "missing".into(),
            root_intent: ControlIntent::GetCPUUsage,
            nodes: vec![
                TaskNode {
                    node_id: "a".into(),
                    intent: ControlIntent::GetCPUUsage,
                    dependencies: vec!["nonexistent".into()],
                },
            ],
            edges: vec![],
            status: TaskGraphStatus::Created,
        };
        assert!(matches!(
            validate_task_graph(&graph),
            Err(TaskGraphError::MissingDependency { .. })
        ));
    }

    #[test]
    fn test_validate_determinism_100_runs() {
        let intent = ControlIntent::GetCPUUsage;
        let graph = build_task_graph(&intent);
        let first = validate_task_graph(&graph);
        for _ in 0..100 {
            assert_eq!(validate_task_graph(&graph), first);
        }
    }

    #[test]
    fn test_topological_layers_single_node() {
        let intent = ControlIntent::GetCPUUsage;
        let graph = build_task_graph(&intent);
        let layers = topological_layers(&graph);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 1);
    }

    #[test]
    fn test_topological_layers_sequential() {
        let nodes = vec![
            TaskNode {
                node_id: "a".into(),
                intent: ControlIntent::GetCPUUsage,
                dependencies: vec![],
            },
            TaskNode {
                node_id: "b".into(),
                intent: ControlIntent::GetMemoryPressure,
                dependencies: vec!["a".into()],
            },
            TaskNode {
                node_id: "c".into(),
                intent: ControlIntent::GetBatteryHealth,
                dependencies: vec!["b".into()],
            },
        ];
        let graph = TaskGraph {
            graph_id: "seq".into(),
            root_intent: ControlIntent::GetCPUUsage,
            nodes,
            edges: vec![],
            status: TaskGraphStatus::Created,
        };
        let layers = topological_layers(&graph);
        assert_eq!(layers.len(), 3);
        assert_eq!(layers[0], vec!["a"]);
        assert_eq!(layers[1], vec!["b"]);
        assert_eq!(layers[2], vec!["c"]);
    }

    #[test]
    fn test_topological_layers_independent_nodes() {
        let nodes = vec![
            TaskNode {
                node_id: "a".into(),
                intent: ControlIntent::GetCPUUsage,
                dependencies: vec![],
            },
            TaskNode {
                node_id: "b".into(),
                intent: ControlIntent::GetMemoryPressure,
                dependencies: vec![],
            },
            TaskNode {
                node_id: "c".into(),
                intent: ControlIntent::GetBatteryHealth,
                dependencies: vec!["a".into(), "b".into()],
            },
        ];
        let graph = TaskGraph {
            graph_id: "indep".into(),
            root_intent: ControlIntent::GetCPUUsage,
            nodes,
            edges: vec![],
            status: TaskGraphStatus::Created,
        };
        let layers = topological_layers(&graph);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].len(), 2); // a and b (order may vary)
        assert!(layers[0].contains(&"a".to_string()));
        assert!(layers[0].contains(&"b".to_string()));
        assert_eq!(layers[1], vec!["c"]);
    }
}
