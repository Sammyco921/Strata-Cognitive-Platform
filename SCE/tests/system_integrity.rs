use strata_kill_test::platform::capability::build_standard_capability_graph;
use strata_kill_test::platform::control::ControlLayer;
use strata_kill_test::platform::control::ControlResult;
use strata_kill_test::platform::control::ControlSource;
use strata_kill_test::platform::control::DenialReason;
use strata_kill_test::platform::control::event::ControlOutcome;
use strata_kill_test::platform::control::intent::ControlIntent;
use strata_kill_test::platform::control::permission::PermissionManager;
use strata_kill_test::platform::control::pipeline::ControlPipeline;
use strata_kill_test::platform::control::task_graph::{
    validate_capability_tool_consistency, validate_task_graph, validate_task_graph_strict,
    TaskGraph, TaskGraphStatus, TaskNode,
};
use strata_kill_test::platform::control::verification::EventStreamVerifier;
use strata_kill_test::platform::execution_graph::graph::ToolCallPayload;
use strata_kill_test::platform::execution_graph::tools::build_d1_executor;
use std::collections::BTreeSet;

/// Build a test ControlLayer with standard capabilities.
fn test_layer() -> ControlLayer {
    let graph = build_standard_capability_graph();
    let pipeline = ControlPipeline::new(build_d1_executor());
    let pm = PermissionManager::new();
    ControlLayer::new(graph, pipeline, pm)
}

// ── Test 1: Deterministic Execution (100 runs identical) ──────────

#[test]
fn f7_deterministic_execution_100_runs_identical() {
    let intent = ControlIntent::GetCPUUsage;

    let mut first_layer = test_layer();
    let first_result = first_layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    for i in 0..100 {
        let mut layer = test_layer();
        let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

        let both_ok = matches!((&first_result, &result), (ControlResult::Ok(_), ControlResult::Ok(_)));
        let both_denied = matches!((&first_result, &result), (ControlResult::Denied(_), ControlResult::Denied(_)));
        let both_error = matches!((&first_result, &result), (ControlResult::Error(_), ControlResult::Error(_)));

        assert!(
            both_ok || both_denied || both_error,
            "run {}: inconsistent outcomes: {:?} vs {:?}",
            i, first_result, result
        );
    }
}

// ── Test 2: Replay Equality (live vs replay) ─────────────────────

#[test]
fn f7_replay_equality_live_vs_replay() {
    let intent = ControlIntent::GetCPUUsage;

    // Live execution
    let mut live_layer = test_layer();
    let _live_result = live_layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    // Replay execution — new layer, same intent
    let mut replay_layer = test_layer();
    let _replay_result = replay_layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    // Compare event streams
    let live_events = live_layer.event_stream();
    let replay_events = replay_layer.event_stream();

    assert_eq!(
        live_events.event_count(),
        replay_events.event_count(),
        "Live and replay must produce same number of events"
    );

    for (i, (live_e, replay_e)) in live_events.iter().zip(replay_events.iter()).enumerate() {
        assert_eq!(
            live_e.timestamp_sequence, replay_e.timestamp_sequence,
            "Event {}: sequence mismatch", i
        );
        assert_eq!(
            live_e.intent, replay_e.intent,
            "Event {}: intent mismatch", i
        );
    }
}

// ── Test 3: Failure Recording Test ────────────────────────────────

#[test]
fn f7_failure_recording_completeness() {
    let intent = ControlIntent::SystemDiagnostics {
        category: strata_kill_test::platform::control::intent::DiagCategory::All,
    };

    let mut layer = test_layer();
    let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    // Must be denied (IntentNotRecognized)
    match result {
        ControlResult::Denied(DenialReason::IntentNotRecognized(_)) => {} // expected
        ref other => panic!("expected IntentNotRecognized, got {:?}", other),
    }

    // Event stream must contain the denial event
    assert!(
        layer.event_stream().event_count() > 0,
        "Failure must produce events in the stream"
    );

    // Event stream must be consistent
    EventStreamVerifier::verify_all(layer.event_stream())
        .expect("Event stream must be consistent even after failure");
}

// ── Test 4: Graph Validation Failure Test ─────────────────────────

#[test]
fn f7_graph_validation_failure_rejected() {
    // Empty graph
    let empty = TaskGraph {
        graph_id: "empty".into(),
        root_intent: ControlIntent::GetCPUUsage,
        nodes: vec![],
        edges: vec![],
        status: TaskGraphStatus::Created,
    };
    assert!(
        validate_task_graph(&empty).is_err(),
        "Empty graph must fail validation"
    );

    // Graph with cycle
    let cycle = TaskGraph {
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
    assert!(
        validate_task_graph(&cycle).is_err(),
        "Cyclic graph must fail validation"
    );

    // Graph with unrecognized intent via strict validation
    let cap_graph = build_standard_capability_graph();
    let bad_intent = TaskGraph {
        graph_id: "bad".into(),
        root_intent: ControlIntent::SystemDiagnostics {
            category: strata_kill_test::platform::control::intent::DiagCategory::All,
        },
        nodes: vec![
            TaskNode {
                node_id: "n0".into(),
                intent: ControlIntent::SystemDiagnostics {
                    category: strata_kill_test::platform::control::intent::DiagCategory::All,
                },
                dependencies: vec![],
            },
        ],
        edges: vec![],
        status: TaskGraphStatus::Created,
    };
    assert!(
        validate_task_graph_strict(&bad_intent, &cap_graph).is_err(),
        "Strict validation must reject unrecognized intents"
    );
}

// ── Test 5: Event Stream Completeness ─────────────────────────────

#[test]
fn f7_event_stream_completeness() {
    let mut layer = test_layer();

    let intents = vec![
        ControlIntent::GetCPUUsage,
        ControlIntent::GetMemoryPressure,
        ControlIntent::GetBatteryHealth,
    ];

    for intent in &intents {
        let _ = layer.execute(intent, ControlSource::Cli, "test_user", "test_session");
    }

    // Every execution must produce events
    assert!(
        layer.event_stream().event_count() >= intents.len(),
        "Must have at least one event per intent"
    );

    // Event ordering must be valid
    EventStreamVerifier::verify_event_ordering(layer.event_stream())
        .expect("Event ordering must be valid");

    // No orphan events
    EventStreamVerifier::verify_no_orphan_events(layer.event_stream())
        .expect("No orphan events allowed");

    // Each event must have increasing sequence numbers
    let mut prev_seq: Option<u64> = None;
    for event in layer.event_stream().iter() {
        if let Some(prev) = prev_seq {
            assert!(
                event.timestamp_sequence > prev,
                "Sequences must be strictly increasing"
            );
        }
        prev_seq = Some(event.timestamp_sequence);
    }
}

// ── Test 6: Permission Consistency Test ───────────────────────────

#[test]
fn f7_permission_consistency() {
    let test_cases: Vec<(ControlIntent, &str)> = vec![
        (ControlIntent::FileRead { path: "/tmp/test.txt".into() }, "read_only"),
        (ControlIntent::FileWrite { path: "/tmp/test.txt".into(), content: "data".into() }, "user_confirmed"),
        (ControlIntent::FileDelete { path: "/tmp/test.txt".into() }, "user_confirmed"),
    ];

    let cap_graph = build_standard_capability_graph();
    for (intent, expected_tier) in &test_cases {
        let node = cap_graph.match_intent(intent)
            .unwrap_or_else(|| panic!("Intent {:?} should match capability", intent));
        assert_eq!(
            node.required_permission.label(),
            *expected_tier,
            "Intent {:?} should require {}",
            intent, expected_tier
        );
    }
}

// ── Test 7: Tool Execution Trace Integrity ────────────────────────

#[test]
fn f7_tool_execution_trace_integrity() {
    let mut layer = test_layer();

    // Execute a tool intent
    let intent = ControlIntent::GetCPUUsage;
    let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    // Execution must produce a valid result (Ok or Error, never Denied)
    match &result {
        ControlResult::Denied(reason) => panic!("Should not be denied: {:?}", reason),
        ControlResult::Ok(payload) => {
            assert!(!payload.control_event_id.is_empty(), "Must have event ID");
        }
        ControlResult::Error(e) => {
            assert!(!e.to_message().is_empty(), "Error must have message");
        }
        _ => {}
    }

    // Event stream must be consistent
    EventStreamVerifier::verify_all(layer.event_stream())
        .expect("Event stream must be consistent");

    // Event stream must contain events
    assert!(
        layer.event_stream().event_count() > 0,
        "Must have at least one event"
    );
}

// ── Phase G — Tool Coverage Alignment Tests ─────────────────────

#[test]
fn g1_capability_graph_executor_parity() {
    let cap_graph = build_standard_capability_graph();
    let executor = build_d1_executor();

    // Every capability must have a registered executor handler
    let result = validate_capability_tool_consistency(&cap_graph, &executor);
    assert!(result.is_ok(), "Capability-ToolExecutor parity check failed:\n{}", result.unwrap_err());

    // Every registered executor tool must correspond to a capability
    let cap_tool_names: BTreeSet<String> = cap_graph
        .all_nodes()
        .iter()
        .map(|n| n.tool_contract.tool_name.clone())
        .collect();
    let exec_tool_names: std::collections::BTreeSet<String> = executor
        .list_tools()
        .iter()
        .map(|t| t.name.clone())
        .collect();

    // Symmetric difference must be empty
    let only_in_cap: Vec<_> = cap_tool_names.difference(&exec_tool_names).collect();
    let only_in_exec: Vec<_> = exec_tool_names.difference(&cap_tool_names).collect();

    assert!(
        only_in_cap.is_empty(),
        "Tools declared in CapabilityGraph but missing from ToolExecutor: {:?}",
        only_in_cap
    );
    assert!(
        only_in_exec.is_empty(),
        "Tools registered in ToolExecutor but missing from CapabilityGraph: {:?}",
        only_in_exec
    );

    assert_eq!(cap_tool_names.len(), exec_tool_names.len());
    assert_eq!(cap_graph.capability_count(), 21);
    assert_eq!(executor.tool_count(), 21);
}

#[test]
fn g2_orphan_capability_detection() {
    let cap_graph = build_standard_capability_graph();
    let executor = build_d1_executor();

    // No capability should declare a tool without a handler
    for node in cap_graph.all_nodes() {
        assert!(
            executor.has_handler(&node.tool_contract.tool_name),
            "Orphan capability node '{}' (id={}) — tool '{}' has no executor handler",
            node.intent_tag.0, node.id, node.tool_contract.tool_name
        );
    }
}

#[test]
fn g3_missing_handler_detection() {
    let cap_graph = build_standard_capability_graph();
    let executor = build_d1_executor();

    // Validate via the startup assertion function
    let result = validate_capability_tool_consistency(&cap_graph, &executor);
    assert!(result.is_ok(), "Missing handler(s) detected:\n{}", result.unwrap_err());
}

#[test]
fn g4_all_valid_tools_execute_successfully() {
    let executor = build_d1_executor();

    // D3 system introspection tools execute without arguments
    let d3_tools = [
        strata_kill_test::platform::execution_graph::tools::TOOL_GET_CPU_USAGE,
        strata_kill_test::platform::execution_graph::tools::TOOL_GET_MEMORY_PRESSURE,
        strata_kill_test::platform::execution_graph::tools::TOOL_GET_STORAGE_USAGE,
        strata_kill_test::platform::execution_graph::tools::TOOL_GET_SYSTEM_UPTIME,
        strata_kill_test::platform::execution_graph::tools::TOOL_GET_DISK_HEALTH,
    ];

    for tool_name in &d3_tools {
        let call = ToolCallPayload {
            tool_name: tool_name.to_string(),
            args: "".into(),
        };
        let result = executor.execute(&call);
        assert!(
            result.success,
            "D3 tool '{}' should succeed: got result='{}'",
            tool_name, result.result
        );
        assert_eq!(result.tool_name, *tool_name);
    }

    // D2 list_apps should succeed
    let list_apps_call = ToolCallPayload {
        tool_name: strata_kill_test::platform::execution_graph::tools::TOOL_LIST_APPS.to_string(),
        args: "".into(),
    };
    let list_result = executor.execute(&list_apps_call);
    assert!(list_result.success, "list_apps should succeed");
}

#[test]
fn g5_invalid_tool_returns_deterministic_error() {
    let executor = build_d1_executor();

    let call = ToolCallPayload {
        tool_name: "__nonexistent_tool_xyzzy__".into(),
        args: "".into(),
    };
    let first = executor.execute(&call);
    assert!(!first.success, "Unknown tool must produce error");
    assert!(first.result.contains("ERROR"), "Error result must contain 'ERROR'");

    // Must be deterministic across 100 runs
    for _ in 0..100 {
        let result = executor.execute(&call);
        assert_eq!(result, first, "Unknown tool error must be deterministic");
    }
}

#[test]
fn g6_event_trace_completeness() {
    let mut layer = test_layer();

    let intent = ControlIntent::GetCPUUsage;
    let result = layer.execute(&intent, ControlSource::Cli, "test_user", "test_session");

    match &result {
        ControlResult::Ok(payload) => {
            assert!(!payload.control_event_id.is_empty(), "Event ID must be populated");
        }
        ControlResult::Denied(reason) => {
            panic!("GetCPUUsage should not be denied: {:?}", reason);
        }
        ControlResult::Error(e) => {
            // D3 tools may fail if OS commands fail, but must at least produce events
            assert!(!e.to_message().is_empty(), "Error must have message");
        }
        _ => {}
    }

    // Event stream must be consistent
    EventStreamVerifier::verify_all(layer.event_stream())
        .expect("Event stream must be consistent");

    // Events must contain capability_id and tool_name in their phase traces
    // (except graph-level outcome events which are aggregate summaries)
    for event in layer.event_stream().iter() {
        // Skip graph-level outcome events — they are summary events
        if event.id.starts_with("tg_outcome_") {
            continue;
        }

        let trace = &event.phase_trace;
        assert!(
            trace.capability_id.is_some() || matches!(&event.outcome, ControlOutcome::Denied { .. }),
            "Event {} must have capability_id or be a denial (outcome={:?})",
            event.id, event.outcome
        );
        // Tool name should be present for execution events
        if !matches!(&event.outcome, ControlOutcome::Denied { .. }) {
            assert!(
                trace.tool_name.is_some(),
                "Event {} must have tool_name for execution events",
                event.id
            );
        }
    }

    // Every execution must produce at least one event
    assert!(
        layer.event_stream().event_count() > 0,
        "Must have at least one event in the stream"
    );
}

