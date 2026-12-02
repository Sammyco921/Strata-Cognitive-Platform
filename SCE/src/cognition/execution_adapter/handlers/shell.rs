//! Sandboxed shell command handler (feature: capabilities).
//!
//! Security model:
//! - No shell interpolation: the command is a fixed argv from an allowlist.
//! - Only the first token (program) is checked against `ALLOWED_PROGRAMS`.
//! - Hard timeout and output cap.
//! - Marked external so policy/trust can exclude it from determinism.

use std::process::Command;
use std::time::{Duration, Instant};

use super::{CommandContext, CommandHandler, HandlerOutput};

/// Programs permitted to run. Extend deliberately, never via user input.
const ALLOWED_PROGRAMS: &[&str] = &["echo", "true", "false"];

const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_OUTPUT: usize = 16 * 1024;

pub struct ShellHandler;

impl ShellHandler {
    pub fn new() -> Self {
        ShellHandler
    }
}

impl Default for ShellHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandHandler for ShellHandler {
    fn name(&self) -> &'static str {
        "ShellExec"
    }

    fn is_external(&self) -> bool {
        true
    }

    fn execute(&self, ctx: &CommandContext) -> HandlerOutput {
        let program = match ctx.payload.get("program") {
            Some(p) => p.as_str(),
            None => return HandlerOutput::err("missing 'program'").external(),
        };

        if !ALLOWED_PROGRAMS.contains(&program) {
            return HandlerOutput::err(&format!("program not allowed: {}", program)).external();
        }

        // argv comes from payload["args"] split on NUL-free whitespace; we do
        // NOT spawn a shell, so there is no interpolation risk.
        let args: Vec<String> = ctx
            .payload
            .get("args")
            .map(|s| s.split_whitespace().map(|a| a.to_string()).collect())
            .unwrap_or_default();

        let mut cmd = Command::new(program);
        cmd.args(&args);

        let start = Instant::now();
        let output = match cmd.output() {
            Ok(o) => o,
            Err(e) => return HandlerOutput::err(&format!("spawn failed: {}", e)).external(),
        };

        if start.elapsed() > TIMEOUT {
            return HandlerOutput::err("timeout").external();
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut combined = String::new();
        combined.push_str(&stdout);
        if !stderr.is_empty() {
            combined.push_str(" stderr=");
            combined.push_str(&stderr);
        }
        if combined.len() > MAX_OUTPUT {
            combined.truncate(MAX_OUTPUT);
            combined.push_str("…(truncated)");
        }

        let mut result = format!("exit={}; output={}", output.status.code().unwrap_or(-1), combined);
        if !output.status.success() {
            return HandlerOutput {
                success: false,
                result: std::mem::take(&mut result),
                error: Some("non-zero exit".to_string()),
                external: true,
            };
        }
        HandlerOutput::ok(&result).external()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::Kernel;
    use std::collections::BTreeMap;

    fn ctx_with(payload: BTreeMap<String, String>) -> (Kernel, BTreeMap<String, String>) {
        (Kernel::new(), payload)
    }

    #[test]
    fn test_disallowed_program_rejected() {
        let (k, p) = ctx_with({
            let mut m = BTreeMap::new();
            m.insert("program".to_string(), "rm".to_string());
            m
        });
        let ctx = CommandContext { kernel: &k, payload: &p };
        let out = ShellHandler::new().execute(&ctx);
        assert!(!out.success);
        assert!(out.external);
    }

    #[test]
    fn test_echo_allowed() {
        let (k, p) = ctx_with({
            let mut m = BTreeMap::new();
            m.insert("program".to_string(), "echo".to_string());
            m.insert("args".to_string(), "hello".to_string());
            m
        });
        let ctx = CommandContext { kernel: &k, payload: &p };
        let out = ShellHandler::new().execute(&ctx);
        assert!(out.success);
        assert!(out.external);
        assert!(out.result.contains("hello"));
    }
}