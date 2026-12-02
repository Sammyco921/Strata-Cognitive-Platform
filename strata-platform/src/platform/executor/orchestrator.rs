use crate::platform::executor::state::{
    ExecutionSession, TerminationReason, ToolCallRecord, ToolResultRecord,
};
use crate::platform::external_api::ExternalApi;
use crate::platform::model::outlet::{CanonicalModelResponse, ModelStructuredOutput};
use crate::platform::model::ModelEngine;
use crate::platform::tool::executor::ToolExecutor;
use crate::platform::tool::types::{ToolContext, ToolInput};

/// Single-iteration execution orchestrator.
///
/// Processes one CanonicalModelResponse: extracts ToolCall, executes via
/// ToolExecutor, and calls ModelEngine for text response synthesis.
/// Does NOT manage the outer loop — use OrchestratorLoop for multi-step.
///
/// ## Contract
/// - Does not mutate kernel, registry, or provider state
/// - Tool failures are captured, never corrupt system state
/// - ModelEngine called only after successful tool execution
/// - Context injection uses only tool results, no hidden state
pub struct ExecutionOrchestrator {
    pub(crate) tool_executor: ToolExecutor,
    pub(crate) max_iterations: usize,
}

impl ExecutionOrchestrator {
    pub fn new(tool_executor: ToolExecutor, max_iterations: usize) -> Self {
        ExecutionOrchestrator {
            tool_executor,
            max_iterations,
        }
    }

    /// Execute one iteration: process ToolCall, run tool, synthesize response.
    ///
    /// Takes an existing ExecutionSession (for continuation) and updates it
    /// in place. If the session is already complete, this is a no-op.
    ///
    /// ## Flow
    /// 1. Inspect CanonicalModelResponse.structured
    /// 2. If Text only → set NoToolCall, return immediately
    /// 3. If ToolCall → execute via ToolExecutor
    /// 4. Store result in session
    /// 5. Call ModelEngine for text response synthesis
    /// 6. Set termination_reason based on outcome
    pub fn execute(
        &self,
        session: &mut ExecutionSession,
        response: &CanonicalModelResponse,
        external: &ExternalApi<'_>,
    ) {
        if session.is_complete() {
            return;
        }

        match &response.structured {
            Some(ModelStructuredOutput::ToolCall { tool_id, arguments }) => {
                let call_index = session.iteration_count;

                // Record the tool call
                session.tool_calls.push(ToolCallRecord {
                    tool_id: tool_id.clone(),
                    arguments: arguments.clone(),
                    call_index,
                });

                // Build tool input with deterministic context
                let tool_input = ToolInput {
                    args: arguments.clone(),
                    context: ToolContext {
                        session_id: Some(session.session_id.clone()),
                        trace_id: None,
                    },
                };

                // Execute the tool
                match self.tool_executor.execute(tool_id, tool_input) {
                    Ok(tool_result) => {
                        let is_failure = !tool_result.success;

                        session.tool_results.push(ToolResultRecord {
                            tool_id: tool_id.clone(),
                            call_index,
                            result: tool_result.clone(),
                        });

                        // Check for execution failure
                        if is_failure {
                            let err_msg = tool_result
                                .error
                                .unwrap_or_else(|| "Unknown tool error".to_string());
                            session.termination_reason =
                                Some(TerminationReason::NonRecoverableError);
                            session.final_output =
                                Some(format!("Tool execution failed: {}", err_msg));
                            return;
                        }

                        // Check for STOP signal
                        if Self::is_stop_signal(&tool_result) {
                            session.termination_reason = Some(TerminationReason::StopSignal);
                            session.final_output = Some(response.response_text.clone());
                            return;
                        }

                        // Call ModelEngine for response synthesis
                        let output = self.synthesize_tool_response(session, response, external);
                        session.final_output = Some(output);
                        session.iteration_count += 1;

                        // Check for Empty response from ModelEngine
                        if session
                            .final_output
                            .as_ref()
                            .map_or(false, |o| o.is_empty())
                        {
                            session.termination_reason = Some(TerminationReason::EmptyResponse);
                        } else {
                            session.termination_reason = Some(TerminationReason::Completed);
                        }
                    }
                    Err(err) => {
                        // Tool not found — non-recoverable
                        session.termination_reason =
                            Some(TerminationReason::NonRecoverableError);
                        session.final_output =
                            Some(format!("Tool execution failed: {}", err));
                    }
                }
            }
            _ => {
                // Text only — no tool to execute
                session.termination_reason = Some(TerminationReason::NoToolCall);
                session.final_output = Some(response.response_text.clone());
            }
        }
    }

    /// Synthesize a text response after tool execution.
    ///
    /// Calls ModelEngine as the step function: parses the original input
    /// for intent, generates a system description, and appends tool result
    /// information. This is the deterministic context injection point.
    fn synthesize_tool_response(
        &self,
        session: &ExecutionSession,
        _response: &CanonicalModelResponse,
        external: &ExternalApi<'_>,
    ) -> String {
        let intent = ModelEngine::parse_intent(&session.input, external);
        let model_response = ModelEngine::synthesize_response(&intent, vec![]);

        if let Some(last_result) = session.tool_results.last() {
            let tool_out =
                serde_json::to_string(&last_result.result.output).unwrap_or_default();
            format!(
                "{}\n\nTool result ({}): {}",
                model_response.content, last_result.tool_id, tool_out
            )
        } else {
            model_response.content
        }
    }

    /// Check whether a ToolResult contains an explicit STOP signal.
    ///
    /// STOP signal is a boolean `stop: true` field in the tool output.
    fn is_stop_signal(result: &crate::platform::tool::types::ToolResult) -> bool {
        result
            .output
            .get("stop")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn max_iterations(&self) -> usize {
        self.max_iterations
    }

    pub fn tool_executor(&self) -> &ToolExecutor {
        &self.tool_executor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::api::public::PlatformApi;
    use crate::platform::model::outlet::{
        CanonicalModelResponse, ModelMetadata, ModelStructuredOutput,
    };
    use crate::platform::executor::state::generate_session_id;
    use crate::platform::tool::r#trait::Tool;
    use crate::platform::tool::types::{ToolResult, ToolSchema};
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

    #[derive(Debug)]
    struct StopTool;

    impl Tool for StopTool {
        fn execute(&self, _input: ToolInput) -> ToolResult {
            ToolResult {
                success: true,
                output: serde_json::json!({"stop": true, "message": "stopping"}),
                error: None,
            }
        }
    }

    #[derive(Debug)]
    struct FailTool;

    impl Tool for FailTool {
        fn execute(&self, _input: ToolInput) -> ToolResult {
            ToolResult {
                success: false,
                output: serde_json::json!({}),
                error: Some("something went wrong".to_string()),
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
                description: "echo".to_string(),
                input_schema: serde_json::json!({}),
            },
        );
        reg.register(
            "stop".to_string(),
            Arc::new(StopTool),
            ToolSchema {
                name: "stop".to_string(),
                description: "stops".to_string(),
                input_schema: serde_json::json!({}),
            },
        );
        reg.register(
            "fail".to_string(),
            Arc::new(FailTool),
            ToolSchema {
                name: "fail".to_string(),
                description: "fails".to_string(),
                input_schema: serde_json::json!({}),
            },
        );
        reg
    }

    fn make_orchestrator() -> ExecutionOrchestrator {
        let executor = ToolExecutor::new(make_registry());
        ExecutionOrchestrator::new(executor, 5)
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

    fn make_tool_call_response(tool_id: &str, args: serde_json::Value) -> CanonicalModelResponse {
        CanonicalModelResponse {
            response_text: format!("Calling {}", tool_id),
            confidence: 1.0,
            referenced_snapshots: vec![],
            provider_id: "test".to_string(),
            model_metadata: ModelMetadata {
                provider_version: "1.0".to_string(),
                latency_ms: None,
            },
            structured: Some(ModelStructuredOutput::ToolCall {
                tool_id: tool_id.to_string(),
                arguments: args,
            }),
        }
    }

    #[test]
    fn test_orchestrator_text_only_no_tool_call() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "hello");
        let response = make_text_response("Hello there");

        orch.execute(&mut session, &response, &external);
        assert_eq!(
            session.termination_reason,
            Some(TerminationReason::NoToolCall)
        );
        assert_eq!(session.final_output, Some("Hello there".to_string()));
        assert!(session.tool_calls.is_empty());
    }

    #[test]
    fn test_orchestrator_tool_call_executed() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "find nodes");
        let response = make_tool_call_response("echo", serde_json::json!({"msg": "hello"}));

        orch.execute(&mut session, &response, &external);
        assert_eq!(
            session.termination_reason,
            Some(TerminationReason::Completed)
        );
        assert_eq!(session.tool_calls.len(), 1);
        assert_eq!(session.tool_results.len(), 1);
        assert_eq!(session.tool_calls[0].tool_id, "echo");
        assert!(session.final_output.is_some());
        assert!(session.final_output.as_ref().unwrap().contains("echo"));
    }

    #[test]
    fn test_orchestrator_stop_signal() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "stop");
        let response = make_tool_call_response("stop", serde_json::json!({}));

        orch.execute(&mut session, &response, &external);
        assert_eq!(
            session.termination_reason,
            Some(TerminationReason::StopSignal)
        );
        assert_eq!(session.tool_calls.len(), 1);
        assert_eq!(session.tool_results.len(), 1);
    }

    #[test]
    fn test_orchestrator_tool_failure_non_recoverable() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "fail");
        let response = make_tool_call_response("fail", serde_json::json!({}));

        orch.execute(&mut session, &response, &external);
        assert_eq!(
            session.termination_reason,
            Some(TerminationReason::NonRecoverableError)
        );
        assert_eq!(session.tool_calls.len(), 1);
        assert!(session.final_output.as_ref().unwrap().contains("failed"));
    }

    #[test]
    fn test_orchestrator_nonexistent_tool() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "nonexistent");
        let response = make_tool_call_response("nonexistent", serde_json::json!({}));

        orch.execute(&mut session, &response, &external);
        assert_eq!(
            session.termination_reason,
            Some(TerminationReason::NonRecoverableError)
        );
        assert_eq!(session.tool_calls.len(), 1);
    }

    #[test]
    fn test_orchestrator_no_op_if_complete() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let mut session = ExecutionSession::new("test", "input");
        session.termination_reason = Some(TerminationReason::Completed);

        let response = make_tool_call_response("echo", serde_json::json!({}));
        orch.execute(&mut session, &response, &external);
        // Should not have processed the tool call since session was complete
        assert!(session.tool_calls.is_empty());
    }

    #[test]
    fn test_orchestrator_session_id_deterministic() {
        let id1 = generate_session_id("same input");
        let id2 = generate_session_id("same input");
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_orchestrator_deterministic_100_runs() {
        let api = PlatformApi::new();
        let external = ExternalApi::from_platform(&api);
        let orch = make_orchestrator();
        let response = make_tool_call_response("echo", serde_json::json!({"test": true}));

        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut session = ExecutionSession::new("test", "deterministic test");
            orch.execute(&mut session, &response, &external);
            let json = serde_json::to_string(&session).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: non-deterministic session",
                    i
                );
            }
        }
    }

    #[test]
    fn test_orchestrator_max_iterations_accessor() {
        let orch = make_orchestrator();
        assert_eq!(orch.max_iterations(), 5);
        assert_eq!(orch.tool_executor().registry().len(), 3);
    }
}
