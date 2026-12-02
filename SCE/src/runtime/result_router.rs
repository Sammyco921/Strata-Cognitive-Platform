//! # ResultRouter — Phase K
//!
//! Route execution results back to original input source.
//!
//! ## Responsibilities
//!
//! - Map ControlResult → RuntimeResponse
//! - Send response back via correct adapter (CLI/UI/message/API)
//! - Format results without modifying execution semantics
//!
//! ## Rules
//!
//! - NO transformation of execution semantics
//! - NO retry logic
//! - NO re-execution
//! - Purely output formatting and routing

use crate::platform::control::ControlResult;
use crate::runtime::RuntimeResponse;

/// Route a ControlResult to the appropriate response format.
///
/// Pure function — no side effects, no state mutation.
/// Takes a ControlResult and produces a RuntimeResponse.
pub fn route_result(result: &ControlResult) -> RuntimeResponse {
    match result {
        ControlResult::Ok(payload) => RuntimeResponse::Success {
            output: payload.output.clone(),
            event_ids: vec![payload.control_event_id.clone()],
        },
        ControlResult::Denied(reason) => RuntimeResponse::Denied {
            reason: format!("{:?}", reason),
        },
        ControlResult::Error(err) => RuntimeResponse::Error {
            message: err.to_message(),
        },
        ControlResult::Composite { results, success } => {
            if *success {
                let outputs: Vec<String> = results
                    .iter()
                    .filter_map(|r| match r {
                        ControlResult::Ok(p) => Some(p.output.clone()),
                        _ => None,
                    })
                    .collect();
                RuntimeResponse::Success {
                    output: outputs.join("\n"),
                    event_ids: results
                        .iter()
                        .filter_map(|r| match r {
                            ControlResult::Ok(p) => Some(p.control_event_id.clone()),
                            _ => None,
                        })
                        .collect(),
                }
            } else {
                let all_failed = results.iter().all(|r| matches!(r, ControlResult::Error(_) | ControlResult::Denied(_)));
                let msg = if all_failed {
                    "composite execution failed".to_string()
                } else {
                    "composite execution partially failed".to_string()
                };
                RuntimeResponse::Error { message: msg }
            }
        }
    }
}

/// Format a RuntimeResponse as a user-friendly string for GUI/CLI output.
///
/// Produces messages that are safe for end-user display:
/// - No internal error types
/// - No kernel terminology
/// - No raw JSON
/// - Technical details appended after a separator for traceability
pub fn format_response(response: &RuntimeResponse) -> String {
    match response {
        RuntimeResponse::Success { output, event_ids } => {
            if output.trim().is_empty() {
                "Strata completed that action.".to_string()
            } else if event_ids.is_empty() {
                output.clone()
            } else {
                format!("{}", output)
            }
        }
        RuntimeResponse::Denied { reason } => {
            format!("Strata can't do that. {}", reason)
        }
        RuntimeResponse::Error { message } => {
            let msg_lower = message.to_lowercase();
            if msg_lower.contains("unrecognized") || msg_lower.contains("unknown") || msg_lower.contains("no intent") {
                "Strata didn't understand that. Try asking in a different way.".to_string()
            } else {
                format!("Strata couldn't complete that action.\n\n{}", message)
            }
        }
        RuntimeResponse::Noop => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::control::ControlResult;
    use crate::platform::control::ControlResultPayload;
    use crate::platform::control::DenialReason;
    use crate::platform::control::error::ExecutionError;

    #[test]
    fn test_route_ok_result() {
        let payload = ControlResultPayload {
            output: "cpu: 50%".into(),
            control_event_id: "evt_001".into(),
            tool_results: vec![],
        };
        let result = ControlResult::Ok(payload);
        match route_result(&result) {
            RuntimeResponse::Success { output, event_ids } => {
                assert_eq!(output, "cpu: 50%");
                assert_eq!(event_ids, vec!["evt_001"]);
            }
            _ => panic!("expected Success"),
        }
    }

    #[test]
    fn test_route_denied() {
        let result = ControlResult::Denied(DenialReason::PermissionNotGranted("test".into()));
        match route_result(&result) {
            RuntimeResponse::Denied { reason } => {
                assert!(reason.contains("test"));
            }
            _ => panic!("expected Denied"),
        }
    }

    #[test]
    fn test_route_error() {
        let result = ControlResult::Error(ExecutionError::UnknownTool {
            tool_name: "bad".into(),
        });
        match route_result(&result) {
            RuntimeResponse::Error { message } => {
                assert!(message.contains("bad"));
            }
            _ => panic!("expected Error"),
        }
    }

    #[test]
    fn test_route_composite_success() {
        let payload1 = ControlResultPayload {
            output: "step1 ok".into(),
            control_event_id: "evt_1".into(),
            tool_results: vec![],
        };
        let payload2 = ControlResultPayload {
            output: "step2 ok".into(),
            control_event_id: "evt_2".into(),
            tool_results: vec![],
        };
        let result = ControlResult::Composite {
            results: vec![ControlResult::Ok(payload1), ControlResult::Ok(payload2)],
            success: true,
        };
        match route_result(&result) {
            RuntimeResponse::Success { output, event_ids } => {
                assert_eq!(output, "step1 ok\nstep2 ok");
                assert_eq!(event_ids, vec!["evt_1", "evt_2"]);
            }
            _ => panic!("expected Success"),
        }
    }

    #[test]
    fn test_route_composite_failure_empty() {
        let result = ControlResult::Composite {
            results: vec![],
            success: false,
        };
        match route_result(&result) {
            RuntimeResponse::Error { message } => {
                assert!(message.contains("failed"), "expected 'failed' in message, got: {}", message);
            }
            _ => panic!("expected Error"),
        }
    }

    #[test]
    fn test_route_composite_all_errors_says_failed() {
        let result = ControlResult::Composite {
            results: vec![
                ControlResult::Error(ExecutionError::UnknownTool { tool_name: "bad".into() }),
                ControlResult::Error(ExecutionError::UnknownTool { tool_name: "worse".into() }),
            ],
            success: false,
        };
        match route_result(&result) {
            RuntimeResponse::Error { message } => {
                assert_eq!(message, "composite execution failed");
            }
            _ => panic!("expected Error"),
        }
    }

    #[test]
    fn test_route_composite_partial_says_partially_failed() {
        let payload = ControlResultPayload {
            output: "ok".into(),
            control_event_id: "e1".into(),
            tool_results: vec![],
        };
        let result = ControlResult::Composite {
            results: vec![
                ControlResult::Ok(payload),
                ControlResult::Error(ExecutionError::UnknownTool { tool_name: "bad".into() }),
            ],
            success: false,
        };
        match route_result(&result) {
            RuntimeResponse::Error { message } => {
                assert_eq!(message, "composite execution partially failed");
            }
            _ => panic!("expected Error"),
        }
    }

    #[test]
    fn test_format_success() {
        let response = RuntimeResponse::Success {
            output: "cpu: 50%".into(),
            event_ids: vec!["evt_001".into()],
        };
        let formatted = format_response(&response);
        assert!(formatted.contains("cpu: 50%"));
    }

    #[test]
    fn test_format_success_no_events() {
        let response = RuntimeResponse::Success {
            output: "hello".into(),
            event_ids: vec![],
        };
        assert_eq!(format_response(&response), "hello");
    }

    #[test]
    fn test_format_denied() {
        let response = RuntimeResponse::Denied {
            reason: "no access".into(),
        };
        let formatted = format_response(&response);
        assert!(formatted.contains("can't do that"));
    }

    #[test]
    fn test_format_error() {
        let response = RuntimeResponse::Error {
            message: "something broke".into(),
        };
        let formatted = format_response(&response);
        assert!(formatted.contains("couldn't complete"));
    }

    #[test]
    fn test_format_empty_success() {
        let response = RuntimeResponse::Success {
            output: "".into(),
            event_ids: vec![],
        };
        let formatted = format_response(&response);
        assert!(formatted.contains("completed that action"));
    }

    #[test]
    fn test_format_noop() {
        assert_eq!(format_response(&RuntimeResponse::Noop), "");
    }
}
