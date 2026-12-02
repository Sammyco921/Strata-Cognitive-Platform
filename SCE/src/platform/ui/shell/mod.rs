use crate::platform::agent::AgentLoopController;
use crate::platform::execution_graph::api::ExternalApi;
use crate::platform::model::capability::tier::CapabilityTier;
use crate::platform::ui::message::UiMessage;
use crate::platform::ui::state::{ModelPreference, UiMode, UiShellState};
use std::io::Write;

/// UiShell provides the ChatGPT-style conversational interface.
///
/// Renders responses, manages input stream, and maintains UI state.
/// NEVER owns ExternalApi, ToolExecutor, ProviderManager, or AgentLoopController.
/// These are received as method parameters from the composition root.
pub struct UiShell {
    state: UiShellState,
    sequence_counter: u64,
}

impl UiShell {
    /// Create a stateless UiShell. No runtime construction occurs.
    pub fn new() -> Self {
        UiShell {
            state: UiShellState::new(),
            sequence_counter: 0,
        }
    }

    /// Run the main UI loop with injected runtime dependencies.
    pub fn run(&mut self, api: &mut ExternalApi, controller: &mut AgentLoopController) {
        self.print_welcome();
        loop {
            self.print_prompt();
            let line = match self.read_line() {
                Some(l) => l,
                None => break,
            };
            if line.is_empty() {
                continue;
            }
            if line.starts_with('/') {
                if !self.handle_command(api, &line) {
                    break;
                }
            } else {
                self.handle_input(api, controller, &line);
            }
        }
    }

    fn read_line(&self) -> Option<String> {
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return None;
        }
        let trimmed = line.trim().to_string();
        if trimmed.is_empty() {
            return None;
        }
        Some(trimmed)
    }

    fn print_prompt(&self) {
        let model = self.state.selected_model.label();
        let tier = self.state.selected_tier.label();
        let session = self.state.active_session_label();
        let mode = self.state.ui_mode.label();
        if self.state.debug_visibility {
            print!("\x1b[90m[{}|{}|{}|{}]\x1b[0m > ", mode, model, tier, session);
        } else {
            print!("> ");
        }
        let _ = std::io::stdout().flush();
    }

    fn print_welcome(&self) {
        println!("╔══════════════════════════════════════╗");
        println!("║     Strata Cognitive Workspace       ║");
        println!("║   v0.25 — UX Control Layer            ║");
        println!("╚══════════════════════════════════════╝");
        println!();
        println!("Type a message to chat, or /help for commands.");
        println!();
    }

    fn handle_command(&mut self, api: &mut ExternalApi, line: &str) -> bool {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return true;
        }
        match parts[0] {
            "/help" | "/h" => {
                self.print_help();
            }
            "/exit" | "/quit" | "/q" => {
                println!("Goodbye.");
                return false;
            }
            "/model" | "/m" => {
                if parts.len() < 2 {
                    println!("Usage: /model <auto|ollama|openai|claude>");
                } else {
                    let pref = match parts[1] {
                        "auto" => ModelPreference::Auto,
                        "ollama" => ModelPreference::Ollama,
                        "openai" => ModelPreference::OpenAI,
                        "claude" => ModelPreference::Claude,
                        _ => {
                            println!("Unknown model: {}. Use: auto, ollama, openai, claude", parts[1]);
                            return true;
                        }
                    };
                    self.state.set_model(pref);
                    println!("Model set to: {}", self.state.selected_model.label());
                }
            }
            "/tier" | "/t" => {
                if parts.len() < 2 {
                    println!("Usage: /tier <light|medium|heavy>");
                } else {
                    let tier = match parts[1] {
                        "light" => CapabilityTier::Light,
                        "medium" => CapabilityTier::Medium,
                        "heavy" => CapabilityTier::Heavy,
                        _ => {
                            println!("Unknown tier: {}. Use: light, medium, heavy", parts[1]);
                            return true;
                        }
                    };
                    self.state.set_tier(tier);
                    println!("Tier set to: {}", self.state.selected_tier.label());
                }
            }
            "/debug" | "/d" => {
                self.state.toggle_debug();
                println!(
                    "Debug mode: {}",
                    if self.state.debug_visibility { "ON" } else { "OFF" }
                );
            }
            "/mode" => {
                if parts.len() < 2 {
                    println!(
                        "Current mode: {} (use /mode <chat|debug|control>)",
                        self.state.ui_mode.label()
                    );
                } else {
                    match parts[1] {
                        "chat" => self.state.set_mode(UiMode::Chat),
                        "debug" => self.state.set_mode(UiMode::Debug),
                        "control" => self.state.set_mode(UiMode::Control),
                        _ => println!("Unknown mode: {}. Use: chat, debug, control", parts[1]),
                    }
                    println!("Mode: {}", self.state.ui_mode.label());
                }
            }
            "/new" | "/n" => {
                self.state.active_session_id = None;
                println!("New session started.");
            }
            "/sessions" | "/s" => {
                let sessions = api.command_api().list_sessions();
                if sessions.is_empty() {
                    println!("No sessions.");
                } else {
                    println!("Sessions ({}):", sessions.len());
                    for s in &sessions {
                        let marker = self
                            .state
                            .active_session_id
                            .as_ref()
                            .map(|a| a == s)
                            .unwrap_or(false);
                        if marker {
                            println!("  * {}", s);
                        } else {
                            println!("    {}", s);
                        }
                    }
                }
            }
            "/session" => {
                if parts.len() < 2 {
                    println!("Usage: /session <session_id>");
                } else {
                    let id = parts[1].to_string();
                    if api.command_api().list_sessions().contains(&id) {
                        self.state.active_session_id = Some(id.clone());
                        println!("Switched to session: {}", id);
                    } else {
                        println!("Session not found: {}", id);
                    }
                }
            }
            "/status" => {
                self.print_status();
            }
            _ => {
                println!("Unknown command: {}. Type /help for commands.", line);
            }
        }
        true
    }

    fn handle_input(&mut self, api: &mut ExternalApi, controller: &mut AgentLoopController, input: &str) {
        let user_msg = UiMessage::new_user(self.sequence_counter, input.to_string());
        self.sequence_counter += 1;
        self.state.chat_history.push(user_msg);

        let max_iterations = match self.state.selected_tier {
            CapabilityTier::Light => 3,
            CapabilityTier::Medium => 5,
            CapabilityTier::Heavy => 10,
        };

        if self.state.debug_visibility || self.state.ui_mode == UiMode::Debug {
            println!(
                "\x1b[90m[processing — tier={} max_iter={}]\x1b[0m",
                self.state.selected_tier.label(),
                max_iterations
            );
            Self::flush_stdout();
        }

        let session = controller.run_loop(input, api, max_iterations);

        self.state.active_session_id = Some(session.session_id.clone());

        let response_content = session
            .last_execution_result
            .as_ref()
            .and_then(|r| r.final_output.clone())
            .unwrap_or_else(|| "<no output>".to_string());

        let termination = session
            .termination_reason
            .as_ref()
            .map(|r| format!("{:?}", r))
            .unwrap_or_else(|| "unknown".to_string());

        let exec_summary = Some(session.execution_graph_state.clone());
        let mem_summary = Some(session.memory_context.clone());
        let assistant_msg = UiMessage::new_assistant(
            self.sequence_counter,
            response_content.clone(),
            exec_summary,
            mem_summary,
        );
        self.sequence_counter += 1;
        self.state.chat_history.push(assistant_msg);

        match self.state.ui_mode {
            UiMode::Chat => {
                self.render_chat(&response_content, &session, &termination);
            }
            UiMode::Debug | UiMode::Control => {
                self.render_debug(&response_content, &session, &termination);
            }
        }
    }

    fn render_chat(
        &self,
        content: &str,
        session: &crate::platform::agent::CognitionSession,
        termination: &str,
    ) {
        println!();
        println!("{}", content);
        if self.state.debug_visibility {
            println!(
                "\x1b[90m[iterations={} termination={}]\x1b[0m",
                session.iteration_count, termination
            );
        }
        println!();
    }

    fn render_debug(
        &self,
        content: &str,
        _session: &crate::platform::agent::CognitionSession,
        _termination: &str,
    ) {
        println!();
        println!("══════════════════ RESPONSE ══════════════════");
        println!("{}", content);
        println!();
    }

    fn flush_stdout() {
        let _ = std::io::stdout().flush();
    }

    fn print_help(&self) {
        println!("Commands:");
        println!("  /help, /h           Show this help");
        println!("  /exit, /quit, /q    Exit");
        println!("  /model <auto|ollama|openai|claude>");
        println!("  /tier <light|medium|heavy>");
        println!("  /mode <chat|debug|control>  Switch UI mode");
        println!("  /debug, /d          Toggle debug visibility");
        println!("  /new, /n            Start new session");
        println!("  /sessions, /s       List sessions");
        println!("  /session <id>       Switch to session");
        println!("  /status             Show current configuration");
        println!();
        println!("Any other input is sent to the agent as a message.");
    }

    fn print_status(&self) {
        println!("Status:");
        println!("  Mode:       {}", self.state.ui_mode.label());
        println!("  Model:      {}", self.state.selected_model.label());
        println!("  Tier:       {}", self.state.selected_tier.label());
        println!("  Debug:      {}", if self.state.debug_visibility { "ON" } else { "OFF" });
        println!("  Session:    {}", self.state.active_session_label());
        println!("  Messages:   {}", self.state.chat_history.len());
    }
}

impl Default for UiShell {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::launcher::CompositionRoot;

    fn make_root() -> CompositionRoot {
        CompositionRoot::build()
    }

    #[test]
    fn test_shell_creation() {
        let shell = UiShell::new();
        assert_eq!(shell.state.ui_mode, UiMode::Chat);
        assert_eq!(shell.state.selected_model, ModelPreference::Auto);
        assert_eq!(shell.state.selected_tier, CapabilityTier::Light);
    }

    #[test]
    fn test_handle_command_model() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(shell.handle_command(&mut root.external_api, "/model openai"));
        assert_eq!(shell.state.selected_model, ModelPreference::OpenAI);
    }

    #[test]
    fn test_handle_command_tier() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(shell.handle_command(&mut root.external_api, "/tier heavy"));
        assert_eq!(shell.state.selected_tier, CapabilityTier::Heavy);
    }

    #[test]
    fn test_handle_command_debug() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(!shell.state.debug_visibility);
        assert!(shell.handle_command(&mut root.external_api, "/debug"));
        assert!(shell.state.debug_visibility);
        assert!(shell.handle_command(&mut root.external_api, "/d"));
        assert!(!shell.state.debug_visibility);
    }

    #[test]
    fn test_handle_command_mode() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(shell.handle_command(&mut root.external_api, "/mode debug"));
        assert_eq!(shell.state.ui_mode, UiMode::Debug);
    }

    #[test]
    fn test_handle_command_new() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        shell.handle_input(&mut root.external_api, &mut root.agent_controller, "first message");
        let old_session = shell.state.active_session_id.clone();
        assert!(shell.handle_command(&mut root.external_api, "/new"));
        assert_ne!(shell.state.active_session_id, old_session);
    }

    #[test]
    fn test_handle_command_exit() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(!shell.handle_command(&mut root.external_api, "/exit"));
    }

    #[test]
    fn test_handle_command_quit() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(!shell.handle_command(&mut root.external_api, "/quit"));
    }

    #[test]
    fn test_handle_command_help_does_not_exit() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        assert!(shell.handle_command(&mut root.external_api, "/help"));
        assert!(shell.handle_command(&mut root.external_api, "/h"));
    }

    #[test]
    fn test_handle_input_adds_messages() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        shell.handle_input(&mut root.external_api, &mut root.agent_controller, "hello");
        assert!(!shell.state.chat_history.is_empty());
    }

    #[test]
    fn test_handle_input_adds_both_user_and_assistant() {
        let mut shell = UiShell::new();
        let mut root = make_root();
        shell.handle_input(&mut root.external_api, &mut root.agent_controller, "test message");
        assert_eq!(shell.state.chat_history.len(), 2);
        assert_eq!(
            shell.state.chat_history[0].role,
            crate::platform::ui::message::UiMessageRole::User
        );
        assert_eq!(
            shell.state.chat_history[1].role,
            crate::platform::ui::message::UiMessageRole::Assistant
        );
    }

    #[test]
    fn test_100_run_shell_creation_determinism() {
        let first = UiShell::new();
        for _ in 0..100 {
            let shell = UiShell::new();
            assert_eq!(shell.state.ui_mode, first.state.ui_mode);
            assert_eq!(shell.state.selected_model, first.state.selected_model);
            assert_eq!(shell.state.selected_tier, first.state.selected_tier);
        }
    }

    #[test]
    fn test_100_run_input_determinism() {
        let mut root = CompositionRoot::build();
        let mut first = UiShell::new();
        first.handle_input(&mut root.external_api, &mut root.agent_controller, "deterministic test");

        for _ in 0..100 {
            let mut root = CompositionRoot::build();
            let mut shell = UiShell::new();
            shell.handle_input(&mut root.external_api, &mut root.agent_controller, "deterministic test");
            assert_eq!(
                shell.state.chat_history.len(),
                first.state.chat_history.len()
            );
            assert_eq!(
                shell.state.chat_history[1].content,
                first.state.chat_history[1].content
            );
        }
    }
}
