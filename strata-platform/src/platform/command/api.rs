// Strata Platform — CommandApi
//
// Authoritative write boundary for the Strata Platform.
// ExternalApi answers questions. CommandApi performs actions.
//
// ## Contract
// - Pure execution boundary — no interpretation, reasoning, or formatting
// - Delegates directly to PlatformApi methods (no logic duplication)
// - ExternalApi remains the only read surface
// - CommandApi MUST NOT generate snapshots, format output, or derive state
//
// ## Architecture
// ```text
// Kernel
//  ↓
// Platform
//  ↓
//  ├── ExternalApi (read)
//  └── CommandApi  (write)
//       ↓
// UI / Service / Future Clients
// ```

use crate::platform::api::public::PlatformApi;
use crate::platform::external_api::ExternalApi;

use super::types::{CommandRequest, CommandResult};

/// Authoritative write boundary for the Strata Platform.
///
/// Wraps PlatformApi mutation methods in a stable write interface.
/// For reads, use `external()` to obtain an `ExternalApi` — the
/// ONLY supported read surface for platform state.
///
/// ## Usage
/// ```ignore
/// let mut api = PlatformApi::new();
/// let mut cmd = CommandApi::from_platform(&mut api);
/// cmd.create_session("s1");
/// cmd.run("find nodes");
/// let sys = cmd.external().get_system_snapshot();
/// ```
pub struct CommandApi<'a> {
    platform: &'a mut PlatformApi,
}

impl<'a> CommandApi<'a> {
    /// Wrap a mutable PlatformApi reference.
    pub fn from_platform(platform: &'a mut PlatformApi) -> Self {
        CommandApi { platform }
    }

    /// Obtain a read-only ExternalApi view into the platform.
    ///
    /// The returned ExternalApi borrows from the same PlatformApi.
    /// ExternalApi is the ONLY supported interface for data queries.
    pub fn external(&self) -> ExternalApi<'_> {
        ExternalApi::from_platform(self.platform)
    }

    // ── Mutations — pure delegation, no additional logic ──────────

    /// Execute a cognition pipeline run.
    /// After calling, use `external().get_system_snapshot()` to read results.
    pub fn run(&mut self, input: &str) {
        self.platform.run(input);
    }

    /// Create a new session. The session becomes active.
    pub fn create_session(&mut self, id: &str) {
        self.platform.create_session(id);
    }

    /// Resume an existing session by ID. Returns true if the session was found.
    pub fn resume_session(&mut self, id: &str) -> bool {
        self.platform.resume_session(id)
    }

    /// Execute a serialized command request, returning a structured result.
    ///
    /// Captures a state checkpoint before mutation. If the command fails,
    /// the platform state is rolled back to the checkpoint.
    /// This is the primary entry point for the HTTP service layer's
    /// POST /command endpoint. Internal callers should use the
    /// type-safe methods (`run`, `create_session`, `resume_session`)
    /// directly.
    pub fn execute(&mut self, request: &CommandRequest) -> CommandResult {
        let checkpoint = self.platform.checkpoint();
        let result = match request {
            CommandRequest::RunInput(input) => {
                self.platform.run(input);
                let sys = self.external().get_system_snapshot();
                CommandResult {
                    success: true,
                    message: format!("Executed: {}", input),
                    session_id: sys.active_session.map(|s| s.session_id),
                }
            }
            CommandRequest::CreateSession(id) => {
                self.platform.create_session(id);
                CommandResult {
                    success: true,
                    message: format!("Created session: {}", id),
                    session_id: Some(id.clone()),
                }
            }
            CommandRequest::ResumeSession(id) => {
                let found = self.platform.resume_session(id);
                if found {
                    CommandResult {
                        success: true,
                        message: format!("Resumed session: {}", id),
                        session_id: Some(id.clone()),
                    }
                } else {
                    CommandResult {
                        success: false,
                        message: format!("Session not found: {}", id),
                        session_id: None,
                    }
                }
            }
        };
        if !result.success {
            self.platform.restore(checkpoint);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::observability::types::SCHEMA_VERSION;

    fn make_api() -> PlatformApi {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api
    }

    // ── Basic delegation ─────────────────────────────────────────────

    #[test]
    fn test_command_api_run() {
        let mut api = PlatformApi::new();
        let mut cmd = CommandApi::from_platform(&mut api);
        cmd.create_session("s1");
        cmd.run("find nodes");
        let sys = cmd.external().get_system_snapshot();
        assert_eq!(sys.trace_count, 1);
        assert!(sys.last_execution.is_some());
    }

    #[test]
    fn test_command_api_create_session() {
        let mut api = PlatformApi::new();
        let mut cmd = CommandApi::from_platform(&mut api);
        cmd.create_session("test");
        let sys = cmd.external().get_system_snapshot();
        assert_eq!(sys.session_count, 1);
        assert!(sys.active_session.is_some());
        assert_eq!(sys.active_session.unwrap().session_id, "test");
    }

    #[test]
    fn test_command_api_resume_session() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api.create_session("s2");
        let mut cmd = CommandApi::from_platform(&mut api);
        assert!(cmd.resume_session("s1"));
        let ex = cmd.external();
        let sessions = ex.list_sessions();
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn test_command_api_resume_nonexistent() {
        let mut api = PlatformApi::new();
        let mut cmd = CommandApi::from_platform(&mut api);
        assert!(!cmd.resume_session("nonexistent"));
    }

    #[test]
    fn test_command_api_external_returns_snapshots() {
        let mut api = make_api();
        let cmd = CommandApi::from_platform(&mut api);
        let ex = cmd.external();
        let sys = ex.get_system_snapshot();
        assert_eq!(sys.schema_version, SCHEMA_VERSION);
        assert_eq!(sys.session_count, 1);
        assert!(sys.trace_count > 0);
    }

    // ── No hidden state — CommandApi adds no state beyond PlatformApi ──

    #[test]
    fn test_command_api_no_hidden_state() {
        let mut api = PlatformApi::new();
        // State before CommandApi
        let before_len = {
            let ex = ExternalApi::from_platform(&api);
            ex.list_sessions().len()
        };

        // Operate through CommandApi
        {
            let mut cmd = CommandApi::from_platform(&mut api);
            cmd.create_session("s1");
        }

        // State after CommandApi — accessible through plain PlatformApi
        let after_len = {
            let ex = ExternalApi::from_platform(&api);
            ex.list_sessions().len()
        };

        assert_eq!(before_len, 0);
        assert_eq!(after_len, 1);
    }

    // ── 100-run determinism ──────────────────────────────────────────

    #[test]
    fn test_command_api_100_run_determinism() {
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            let mut cmd = CommandApi::from_platform(&mut api);
            cmd.create_session("stress");
            cmd.run("find nodes");

            let sys = cmd.external().get_system_snapshot();
            let json = serde_json::to_string(&sys).unwrap();

            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: CommandApi produced non-deterministic state",
                    i
                );
            }
        }
    }

    #[test]
    fn test_command_api_sequence_determinism() {
        // Same sequence of commands → same final state
        let mut reference: Option<String> = None;
        for i in 0..100 {
            let mut api = PlatformApi::new();
            {
                let mut cmd = CommandApi::from_platform(&mut api);
                cmd.create_session("s1");
                cmd.run("find nodes");
                cmd.run("describe graph");
                cmd.create_session("s2");
                cmd.resume_session("s1");
                cmd.run("find nodes");
            }
            let json = serde_json::to_string(&ExternalApi::from_platform(&api).get_system_snapshot()).unwrap();
            if i == 0 {
                reference = Some(json);
            } else {
                assert_eq!(
                    &json,
                    reference.as_ref().unwrap(),
                    "run {}: CommandApi sequence non-deterministic",
                    i
                );
            }
        }
    }

    // ── ExternalApi unchanged after CommandApi operations ────────────

    // ── Rollback behavior ─────────────────────────────────────────────

    #[test]
    fn test_command_api_execute_rollback_on_failure() {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        // Try to resume a nonexistent session — should fail and rollback
        {
            let mut cmd = CommandApi::from_platform(&mut api);
            let result = cmd.execute(&CommandRequest::ResumeSession("nonexistent".to_string()));
            assert!(!result.success);
        }
        // State must be unchanged after failed command
        let after = ExternalApi::from_platform(&api).get_system_snapshot();
        assert_eq!(after.trace_count, 0);
        assert_eq!(after.session_count, 1);
        assert!(after.active_session.is_some());
        assert_eq!(after.active_session.unwrap().session_id, "s1");
    }

    #[test]
    fn test_command_api_execute_no_rollback_on_success() {
        let mut api = PlatformApi::new();
        {
            let mut cmd = CommandApi::from_platform(&mut api);
            let result = cmd.execute(&CommandRequest::RunInput("find nodes".to_string()));
            assert!(result.success);
        }
        let after = ExternalApi::from_platform(&api).get_system_snapshot();
        assert_eq!(after.trace_count, 1);
    }

    #[test]
    fn test_command_api_does_not_affect_external_api_contract() {
        let mut api = PlatformApi::new();
        // Read through ExternalApi directly (not through CommandApi)
        let ex_before = ExternalApi::from_platform(&api);
        assert_eq!(ex_before.list_sessions().len(), 0);

        // Write through CommandApi
        {
            let mut cmd = CommandApi::from_platform(&mut api);
            cmd.create_session("s1");
            cmd.run("find nodes");
        }

        // Read through ExternalApi directly (not through CommandApi)
        let ex_after = ExternalApi::from_platform(&api);
        let sessions = ex_after.list_sessions();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].session_id, "s1");
    }
}
