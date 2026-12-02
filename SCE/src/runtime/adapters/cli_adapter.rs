//! # CLI Adapter — Phase K
//!
//! Reads commands from stdin and writes responses to stdout.
//!
//! Pure translation layer — no execution, no intents, no ControlLayer access.

use crate::runtime::adapters::Adapter;
use crate::runtime::result_router::format_response;
use crate::runtime::{RuntimeEvent, RuntimeResponse, SessionId};
use std::io::{self, BufRead, Write};

/// Adapter for command-line input/output.
pub struct CliAdapter {
    session_id: SessionId,
    prompt: String,
    /// Whether to show the prompt and read interactively.
    interactive: bool,
}

impl CliAdapter {
    pub fn new(session_id: SessionId) -> Self {
        CliAdapter {
            session_id,
            prompt: "> ".into(),
            interactive: true,
        }
    }

    pub fn with_prompt(mut self, prompt: &str) -> Self {
        self.prompt = prompt.to_string();
        self
    }

    pub fn with_non_interactive(mut self) -> Self {
        self.interactive = false;
        self
    }

    /// Display a response to the user.
    pub fn display_response(&self, response: &RuntimeResponse) {
        let formatted = format_response(response);
        if !formatted.is_empty() {
            println!("{}", formatted);
        }
    }
}

impl Adapter for CliAdapter {
    fn name(&self) -> &str {
        "cli"
    }

    fn poll_input(&mut self) -> Option<RuntimeEvent> {
        if !self.interactive {
            return None;
        }

        let mut stdout = io::stdout();
        print!("{}", self.prompt);
        let _ = stdout.flush();

        let mut line = String::new();
        match io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let trimmed = line.trim().to_string();
                if trimmed.is_empty() {
                    return None;
                }
                Some(RuntimeEvent::CliCommand {
                    user_id: "cli_user".to_string(),
                    input: trimmed,
                    session: self.session_id.clone(),
                })
            }
        }
    }
}
