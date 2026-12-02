use crate::platform::executor::orchestrator::ExecutionOrchestrator;
use crate::platform::executor::state::{
    generate_session_id, ExecutionSession, TerminationReason,
};
use crate::platform::external_api::ExternalApi;
use crate::platform::model::outlet::CanonicalModelResponse;

/// Termination-checked execution loop wrapping ExecutionOrchestrator.
///
/// Manages the outer loop: initializes a session, processes one response
/// through the orchestrator, and enforces all termination rules.
///
/// ## Termination Rules (enforced in order)
/// 1. No ToolCall present → stop
/// 2. max_iterations reached → stop
/// 3. ToolCall returns STOP signal → stop
/// 4. ModelEngine returns Empty response → stop
/// 5. Tool execution failure → stop
///
/// ## Contract
/// - Pure orchestration — no AI, planning, or decision logic
/// - Deterministic: same inputs → same ExecutionSession
/// - Does not mutate kernel, registry, or provider state
pub struct OrchestratorLoop;

impl OrchestratorLoop {
    /// Run the full execution loop for one input-response pair.
    ///
    /// Initializes a fresh ExecutionSession, processes the response through
    /// the orchestrator, and returns the completed session.
    ///
    /// For multi-iteration execution, the caller provides the next
    /// CanonicalModelResponse in subsequent calls with the same session.
    pub fn run(
        &self,
        orchestrator: &ExecutionOrchestrator,
        input: &str,
        response: &CanonicalModelResponse,
        external: &ExternalApi<'_>,
    ) -> ExecutionSession {
        let mut session = ExecutionSession::new(&generate_session_id(input), input);

        // Process through orchestrator (max one ToolCall per response)
        orchestrator.execute(&mut session, response, external);

        // Enforce max_iterations safeguard
        if session.iteration_count >= orchestrator.max_iterations() as u64 {
            session.termination_reason = Some(TerminationReason::MaxIterations);
        }

        session
    }

    /// Run the loop with an explicit session_id for deterministic replay.
    pub fn run_with_id(
        &self,
        orchestrator: &ExecutionOrchestrator,
        session_id: &str,
        input: &str,
        response: &CanonicalModelResponse,
        external: &ExternalApi<'_>,
    ) -> ExecutionSession {
        let mut session = ExecutionSession::new(session_id, input);

        orchestrator.execute(&mut session, response, external);

        if session.iteration_count >= orchestrator.max_iterations() as u64 {
            session.termination_reason = Some(TerminationReason::MaxIterations);
        }

        session
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::api::public::PlatformApi;
    use crate::platform::model::outlet::{ModelMetadata, ModelStructuredOutput};
    use crate::platform::tool::executor::ToolExecutor;
    use crate::platform::tool::r#trait::Tool;
    use crate::platform::tool::types::{ToolInput, ToolResult, ToolSchema};
    use crate::platform::tool::ToolRegistry;
    use std::sync::Arc;

    #[derive(Debug)]
    struct EchoTool;

    impl Tool for EchoTool {
        fn execute(&self, input: ToolInput) -> ToolResult {
            ToolResult {
                success: true,
                output: input.args,
                error: None,
            }
        }
    }

    fn make_registry() -> ToolRegistry {
        let mut reg = ToolRegistry::new();
        reg.register(
            "echo".to_string(),
            Arc::new(EchoTool),
            ToolSchema {
                name: "echo".to_string(),
                description: "echoes".to_string(),
                input_schema: serde_json::json!({}),
            },
        );
        reg
    }

    fn make_orchestrator(max_iter: usize) -> ExecutionOrchestrator {
        ExecutionOrchestrator::new(ToolExecutor::new(make_registry()), max_iter)
    }

    fn make_text_response(text: &str) -> CanonicalModelResponse {
        CanonicalModelResponse {
            response_text: text.to_string(),
            confidence: 1.0,
            referenced_snapshots: vec![],
            provider_id: "test".to_string(),
            model_metadata: ModelMetadata {
                provider_version: "1.0".to_string(),
                latency_ms: None,
            },
            structured: None,
        }
    }

    fn make_tool_response(tool_id: &str) -> CanonicalModelResponse {
        CanonicalModelResponse {
            response_text: format!("calling {}", tool_id),
            confidence: 1.0,
            referenced_snapshots: vec![],
            provider_id: "test".to_string(),
            model_metadata: ModelMetadata {
                provider_version: "1.0".to_string(),
                latency_ms: None,
            },
            structured: Some(ModelStructuredOutput::ToolCall {
                tool_id: tool_id.to_string(),
                arguments: serde_json::json!({}),
            }),
        }
    }

    #[test]
    fn test_loop_text_stops_immediately() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(10);
        let loop_ = OrchestratorLoop;

        let session = loop_.run(&orch, "hello", &make_text_response("hi"), &external);
        assert_eq!(session.termination_reason, Some(TerminationReason::NoToolCall));
        assert!(session.tool_calls.is_empty());
    }

    #[test]
    fn test_loop_tool_call_execution() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(10);
        let loop_ = OrchestratorLoop;

        let session = loop_.run(&orch, "find nodes", &make_tool_response("echo"), &external);
        assert_eq!(session.tool_calls.len(), 1);
        assert_eq!(session.tool_results.len(), 1);
        assert!(session.final_output.is_some());
    }

    #[test]
    fn test_loop_max_iterations_enforced() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(0);
        let loop_ = OrchestratorLoop;

        let session = loop_.run(&orch, "test", &make_tool_response("echo"), &external);
        // With max_iterations=0, iteration_count >= 0 → MaxIterations override
        assert_eq!(session.termination_reason, Some(TerminationReason::MaxIterations));
    }

    #[test]
    fn test_loop_with_id_deterministic() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(10);
        let loop_ = OrchestratorLoop;

        let s1 = loop_.run_with_id(&orch, "fixed_id", "input", &make_tool_response("echo"), &external);
        let s2 = loop_.run_with_id(&orch, "fixed_id", "input", &make_tool_response("echo"), &external);

        assert_eq!(
            serde_json::to_string(&s1).unwrap(),
            serde_json::to_string(&s2).unwrap(),
        );
    }

    #[test]
    fn test_loop_100_run_determinism() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(10);
        let loop_ = OrchestratorLoop;

        let mut reference: Option<String> = None;
        for i in 0..100 {
            let session = loop_.run_with_id(
                &orch,
                "det",
                "deterministic test",
                &make_tool_response("echo"),
                &external,
            );
            let json = serde_json::to_string(&session).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: non-deterministic loop output",
                    i
                );
            }
        }
    }

    #[test]
    fn test_loop_trace_snapshot_derivation() {
        use crate::platform::executor::state::ExecutionTraceSnapshot;
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator(10);
        let loop_ = OrchestratorLoop;

        let session = loop_.run(&orch, "test", &make_tool_response("echo"), &external);
        let trace: ExecutionTraceSnapshot = ExecutionTraceSnapshot::from(&session);
        assert_eq!(trace.session_id, session.session_id);
        assert_eq!(trace.tool_call_count, 1);
        assert!(trace.final_output.is_some());
    }
}
