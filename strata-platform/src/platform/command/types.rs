use serde::Serialize;

/// Version of the CommandApi contract.
/// Increment when making breaking changes to CommandRequest or CommandResult.
pub const COMMAND_API_VERSION: u64 = 1;

/// A request to execute a command on the platform.
///
/// Used by the service layer's POST /command endpoint and future remote clients.
/// CommandApi methods are the preferred write interface — this type is for
/// serialization-boundary scenarios (HTTP, IPC, etc.).
#[derive(Debug, Clone, serde::Deserialize)]
pub enum CommandRequest {
    RunInput(String),
    CreateSession(String),
    ResumeSession(String),
}

/// The result of executing a command.
///
/// Always serializable. Contains success status, a human-readable message,
/// and an optional session_id for session-management commands.
#[derive(Debug, Clone, Serialize)]
pub struct CommandResult {
    pub success: bool,
    pub message: String,
    pub session_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_api_version_is_frozen_at_1() {
        assert_eq!(COMMAND_API_VERSION, 1, "COMMAND_API_VERSION has changed — this requires a documented version bump strategy");
    }

    #[test]
    fn test_command_request_schema_frozen() {
        // Verify that CommandRequest has exactly 3 variants
        match CommandRequest::RunInput("test".to_string()) {
            CommandRequest::RunInput(_) => {}
            CommandRequest::CreateSession(_) => {}
            CommandRequest::ResumeSession(_) => {}
        }
    }

    #[test]
    fn test_command_result_schema_frozen() {
        let result = CommandResult {
            success: true,
            message: "test".to_string(),
            session_id: None,
        };
        assert!(result.success);
        assert_eq!(result.message, "test");
        assert!(result.session_id.is_none());
    }

    #[test]
    fn test_command_result_serialization_deterministic() {
        let result = CommandResult {
            success: true,
            message: "hello".to_string(),
            session_id: Some("s1".to_string()),
        };
        let json = serde_json::to_string(&result).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&result).unwrap(), json);
        }
    }
}
