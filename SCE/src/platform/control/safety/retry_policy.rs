//! # RetryPolicy — Phase J3
//!
//! Define deterministic retry behavior for execution failures.
//!
//! ## Rules
//!
//! - Retry ONLY for transient OS-level failures
//! - NEVER retry: permission denied, invalid capability, missing tool
//! - Retry decisions must be deterministic and testable

use crate::platform::control::error::ExecutionError;

/// Determines what happens after a failed execution.
#[derive(Debug, Clone, PartialEq)]
pub enum RetryPolicy {
    /// Do not retry under any circumstances.
    NoRetry,
    /// Retry a fixed number of times with no delay.
    Fixed(u32),
    /// Retry with exponential backoff, up to max attempts.
    ExponentialBackoff(u32),
}

/// The decision after evaluating whether to retry.
#[derive(Debug, Clone, PartialEq)]
pub enum RetryDecision {
    /// Do not retry this execution.
    DoNotRetry,
    /// Retry with the specified delay in milliseconds.
    Retry { delay_ms: u64, attempt: u32 },
}

impl RetryPolicy {
    /// Evaluate whether a failed execution should be retried.
    ///
    /// Returns a RetryDecision based on:
    /// - The error that occurred
    /// - The retry policy
    /// - The current attempt number (0-based)
    pub fn should_retry(&self, error: &ExecutionError, attempt: u32) -> RetryDecision {
        // NEVER retry these error types
        if matches!(
            error,
            ExecutionError::PermissionDenied { .. }
                | ExecutionError::PermissionNoDelegate { .. }
                | ExecutionError::CapabilityNotRegistered { .. }
                | ExecutionError::CapabilityToolNotRegistered { .. }
                | ExecutionError::UnknownTool { .. }
                | ExecutionError::BypassDetected { .. }
                | ExecutionError::InvariantViolation { .. }
        ) {
            return RetryDecision::DoNotRetry;
        }

        match self {
            RetryPolicy::NoRetry => RetryDecision::DoNotRetry,
            RetryPolicy::Fixed(max_retries) => {
                if attempt < *max_retries {
                    RetryDecision::Retry {
                        delay_ms: 0,
                        attempt: attempt + 1,
                    }
                } else {
                    RetryDecision::DoNotRetry
                }
            }
            RetryPolicy::ExponentialBackoff(max_retries) => {
                if attempt < *max_retries {
                    let delay_ms = 100u64 * 2u64.pow(attempt);
                    RetryDecision::Retry {
                        delay_ms,
                        attempt: attempt + 1,
                    }
                } else {
                    RetryDecision::DoNotRetry
                }
            }
        }
    }
}

/// Check whether a given error type is eligible for retry.
pub fn is_retryable(error: &ExecutionError) -> bool {
    matches!(
        error,
        ExecutionError::ToolExecutionFailed { .. }
            | ExecutionError::TaskGraphError { .. }
            | ExecutionError::TaskGraphExecutionError { .. }
            | ExecutionError::CompositeFlattening { .. }
            | ExecutionError::EventCommitFailed { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_retry_never_retries() {
        let policy = RetryPolicy::NoRetry;
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "transient".into(),
        };
        assert_eq!(policy.should_retry(&error, 0), RetryDecision::DoNotRetry);
        assert_eq!(policy.should_retry(&error, 5), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_fixed_retry_within_limit() {
        let policy = RetryPolicy::Fixed(3);
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "transient".into(),
        };
        assert_eq!(
            policy.should_retry(&error, 0),
            RetryDecision::Retry {
                delay_ms: 0,
                attempt: 1
            }
        );
        assert_eq!(
            policy.should_retry(&error, 2),
            RetryDecision::Retry {
                delay_ms: 0,
                attempt: 3
            }
        );
    }

    #[test]
    fn test_fixed_retry_exhausted() {
        let policy = RetryPolicy::Fixed(3);
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "transient".into(),
        };
        assert_eq!(policy.should_retry(&error, 3), RetryDecision::DoNotRetry);
        assert_eq!(policy.should_retry(&error, 10), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_exponential_backoff_delays() {
        let policy = RetryPolicy::ExponentialBackoff(3);
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "transient".into(),
        };
        // attempt 0: 100 * 2^0 = 100ms
        assert_eq!(
            policy.should_retry(&error, 0),
            RetryDecision::Retry {
                delay_ms: 100,
                attempt: 1
            }
        );
        // attempt 1: 100 * 2^1 = 200ms
        assert_eq!(
            policy.should_retry(&error, 1),
            RetryDecision::Retry {
                delay_ms: 200,
                attempt: 2
            }
        );
        // attempt 2: 100 * 2^2 = 400ms
        assert_eq!(
            policy.should_retry(&error, 2),
            RetryDecision::Retry {
                delay_ms: 400,
                attempt: 3
            }
        );
        // attempt 3: exhausted
        assert_eq!(policy.should_retry(&error, 3), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_never_retry_permission_denied() {
        let policies = vec![
            RetryPolicy::NoRetry,
            RetryPolicy::Fixed(5),
            RetryPolicy::ExponentialBackoff(5),
        ];
        let error = ExecutionError::PermissionDenied {
            reason: "not granted".into(),
        };
        for policy in &policies {
            assert_eq!(policy.should_retry(&error, 0), RetryDecision::DoNotRetry);
        }
    }

    #[test]
    fn test_never_retry_unknown_tool() {
        let policy = RetryPolicy::ExponentialBackoff(5);
        let error = ExecutionError::UnknownTool {
            tool_name: "nonexistent".into(),
        };
        assert_eq!(policy.should_retry(&error, 0), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_never_retry_invariant_violation() {
        let policy = RetryPolicy::Fixed(5);
        let error = ExecutionError::InvariantViolation {
            rule: "test".into(),
            details: "broken".into(),
        };
        assert_eq!(policy.should_retry(&error, 0), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_never_retry_bypass_detected() {
        let policy = RetryPolicy::Fixed(5);
        let error = ExecutionError::BypassDetected {
            path: "direct".into(),
        };
        assert_eq!(policy.should_retry(&error, 0), RetryDecision::DoNotRetry);
    }

    #[test]
    fn test_is_retryable_classification() {
        let transient = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "fail".into(),
        };
        let denied = ExecutionError::PermissionDenied {
            reason: "denied".into(),
        };
        let unknown_tool = ExecutionError::UnknownTool {
            tool_name: "bad".into(),
        };
        assert!(is_retryable(&transient));
        assert!(!is_retryable(&denied));
        assert!(!is_retryable(&unknown_tool));
    }

    #[test]
    fn test_deterministic_decisions() {
        let policy = RetryPolicy::ExponentialBackoff(3);
        let error = ExecutionError::ToolExecutionFailed {
            tool_name: "test".into(),
            details: "fail".into(),
        };
        let first = policy.should_retry(&error, 0);
        for _ in 0..50 {
            assert_eq!(policy.should_retry(&error, 0), first);
        }
    }

    #[test]
    fn test_event_commit_failure_is_retryable() {
        let error = ExecutionError::EventCommitFailed {
            reason: "storage full".into(),
        };
        assert!(is_retryable(&error));
        let policy = RetryPolicy::Fixed(2);
        assert_eq!(
            policy.should_retry(&error, 0),
            RetryDecision::Retry {
                delay_ms: 0,
                attempt: 1
            }
        );
    }
}
