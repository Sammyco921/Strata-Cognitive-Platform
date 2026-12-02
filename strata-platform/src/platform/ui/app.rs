// UiApp — ratatui-based Terminal UI Orchestrator
//
// Layout:
//   ┌─ Status Bar ──────────────────────────────────────────────┐
//   │  Strata Platform  │ session  │ N traces  │ M sessions     │
//   ├─ Main Content ────────────────────────────────────────────┤
//   │                                                           │
//   │  Chat / Sessions / Trace Inspector / Snapshot Viewer      │
//   │                                                           │
//   ├─ Input Bar ───────────────────────────────────────────────┤
//   │  > _                                                      │
//   └───────────────────────────────────────────────────────────┘
//
// Keyboard:
//   Enter   Submit input (chat or :command)
//   Tab     Cycle view modes
//   Ctrl+C  Exit
//   q       Exit (when input is empty)

use std::io;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Terminal;

use crate::platform::command::CommandApi;
use crate::platform::model::{fetch_snapshots_for_intent, ModelEngine, ResponseType};
use crate::platform::model::providers::ProviderManager;

use super::state::{ChatRole, UiState, ViewMode};

/// Top-level UI orchestrator backed by ratatui.
///
/// ## Contract
/// - Read access to system state via `command.external()`
/// - Write access reserved for future use via `command.*()`
/// - All interpretation flows through ModelEngine
/// - UI is a pure rendering layer — no system logic, no state mutation
pub struct UiApp<'a> {
    command: &'a mut CommandApi<'a>,
    providers: ProviderManager,
    state: UiState,
    input: String,
    should_quit: bool,
}

impl<'a> UiApp<'a> {
    pub fn new(command: &'a mut CommandApi<'a>) -> Self {
        UiApp {
            command,
            providers: ProviderManager::new(),
            state: UiState::new(),
            input: String::new(),
            should_quit: false,
        }
    }

    pub fn with_session(command: &'a mut CommandApi<'a>, session_id: String) -> Self {
        UiApp {
            command,
            providers: ProviderManager::new(),
            state: UiState::with_session(session_id),
            input: String::new(),
            should_quit: false,
        }
    }

    /// Start the interactive UI loop (ratatui full-screen mode).
    pub fn run(&mut self) {
        enable_raw_mode().unwrap();
        let mut stdout = io::stdout();
        stdout.execute(EnterAlternateScreen).unwrap();
        let backend = ratatui::backend::CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.hide_cursor().unwrap();

        while !self.should_quit {
            terminal.draw(|f| self.draw(f)).unwrap();
            match event::read().unwrap() {
                Event::Key(key) => self.handle_key(key),
                _ => {}
            }
        }

        terminal.show_cursor().unwrap();
        disable_raw_mode().unwrap();
        io::stdout().execute(LeaveAlternateScreen).unwrap();
    }

    // ── Layout ─────────────────────────────────────────

    fn draw(&self, frame: &mut ratatui::Frame) {
        let area = frame.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(3),
            ])
            .split(area);

        self.draw_status_bar(frame, chunks[0]);
        self.draw_main_content(frame, chunks[1]);
        self.draw_input_bar(frame, chunks[2]);
    }

    fn draw_status_bar(&self, frame: &mut ratatui::Frame, area: Rect) {
        let ex = self.command.external();
        let sys = ex.get_system_snapshot();
        let session_part = match &sys.active_session {
            Some(s) => format!("{}  |  {} traces", s.session_id, s.trace_count),
            None => "no session".to_string(),
        };
        let text = format!(" Strata Platform  |  {}  |  {} session(s)", session_part, sys.session_count);
        let bar = Paragraph::new(text)
            .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD));
        frame.render_widget(bar, area);
    }

    fn draw_input_bar(&self, frame: &mut ratatui::Frame, area: Rect) {
        let input_block = Block::default().borders(Borders::TOP).title("Input");
        let text = format!("> {}", self.input);
        let input = Paragraph::new(text.as_str())
            .block(input_block)
            .style(Style::default().fg(Color::White));
        frame.render_widget(input, area);
        // Show cursor at end of input
        let cursor_x = area.x + 2 + self.input.len() as u16;
        let cursor_y = area.y + 1;
        if cursor_x < area.x + area.width {
            frame.set_cursor_position(ratatui::prelude::Position { x: cursor_x, y: cursor_y });
        }
    }

    // ── Main content ───────────────────────────────────

    fn draw_main_content(&self, frame: &mut ratatui::Frame, area: Rect) {
        match self.state.view_mode {
            ViewMode::Chat => self.draw_chat(frame, area),
            ViewMode::Session => self.draw_sessions(frame, area),
            ViewMode::Trace => self.draw_trace(frame, area),
            ViewMode::Snapshot => self.draw_snapshot(frame, area),
            ViewMode::Provider => self.draw_providers(frame, area),
        }
    }

    fn draw_chat(&self, frame: &mut ratatui::Frame, area: Rect) {
        let block = Block::default().borders(Borders::ALL).title("Chat");
        if self.state.chat_history.is_empty() {
            frame.render_widget(
                Paragraph::new(" (no messages yet)\n Type a message to start chatting, or use :commands.")
                    .block(block).style(Style::default().fg(Color::DarkGray)),
                area,
            );
            return;
        }
        let items: Vec<ListItem> = self.state.chat_history.iter().map(|entry| {
            let (prefix, style) = match entry.role {
                ChatRole::User => (" You: ", Style::default().fg(Color::Green)),
                ChatRole::System => (" System: ", Style::default().fg(Color::Yellow)),
                ChatRole::Model => ("", Style::default().fg(Color::White)),
            };
            ListItem::new(format!("{}{}", prefix, entry.content)).style(style)
        }).collect();
        frame.render_widget(List::new(items).block(block), area);
    }

    fn draw_sessions(&self, frame: &mut ratatui::Frame, area: Rect) {
        let ex = self.command.external();
        let sessions = ex.list_sessions();
        let block = Block::default().borders(Borders::ALL).title("Sessions");
        if sessions.is_empty() {
            frame.render_widget(
                Paragraph::new(" (no sessions)\n Run a command to create one.")
                    .block(block).style(Style::default().fg(Color::DarkGray)),
                area,
            );
            return;
        }
        let items: Vec<ListItem> = sessions.iter().map(|s| {
            let indicator = match &self.state.active_session_id {
                Some(id) if id == &s.session_id => "▶ ",
                _ => "  ",
            };
            let status = match s.status {
                crate::platform::session::types::SessionStatus::Active => "active",
                crate::platform::session::types::SessionStatus::Paused => "paused",
                crate::platform::session::types::SessionStatus::Closed => "closed",
            };
            let text = format!("{} {}  ({})  {} traces, {} commands", indicator, s.session_id, status, s.trace_count, s.command_count);
            let style = match &self.state.active_session_id {
                Some(id) if id == &s.session_id => Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                _ => Style::default(),
            };
            ListItem::new(text).style(style)
        }).collect();
        frame.render_widget(List::new(items).block(block), area);
    }

    fn draw_trace(&self, frame: &mut ratatui::Frame, area: Rect) {
        let ex = self.command.external();
        let trace_id = self.state.selected_trace_id.clone().or_else(|| {
            self.state.active_session_id.as_ref().and_then(|sid| {
                ex.list_traces(sid).first().map(|t| t.trace_id.clone())
            })
        });
        let block = Block::default().borders(Borders::ALL).title("Trace Inspector");
        match trace_id.and_then(|id| ex.get_trace_snapshot(&id)) {
            Some(trace) => {
                let mut lines = vec![];
                lines.push(format!(" Input:     {}", trace.raw_input));
                lines.push(format!(" Trace ID:  {}", trace.trace_id));
                lines.push(format!(" Events:    {}", trace.event_count));
                lines.push(format!(" Commands:  {}", trace.command_count));
                lines.push(String::new());
                lines.push(" Stages:".to_string());
                for stage in &trace.stages {
                    let mark = if stage.status == "completed" { "✓" } else { "○" };
                    lines.push(format!("   {}. {}  {}", stage.number, stage.name, mark));
                }
                if trace.policy_summary.total_events > 0 {
                    let p = &trace.policy_summary;
                    lines.push(format!("\n Policy:  {} total, {} approved, {} rejected, {} modified, {} deferred",
                        p.total_events, p.approved, p.rejected, p.modified, p.deferred));
                }
                let c = &trace.coherence_summary;
                lines.push(format!(" Coherence: {} (score: {:.2})",
                    if c.is_valid { "PASS" } else { "FAIL" }, c.score));
                if trace.memory_summary.update_counter > 0 {
                    lines.push(format!(" Memory:  {} updates", trace.memory_summary.update_counter));
                }
                lines.push(format!(" Goals:   {} active", trace.goal_summary.goal_count));
                frame.render_widget(
                    Paragraph::new(lines.join("\n")).block(block).wrap(Wrap { trim: false }),
                    area,
                );
            }
            None => {
                frame.render_widget(
                    Paragraph::new(" (no trace selected — use :inspect <trace_id>)")
                        .block(block).style(Style::default().fg(Color::DarkGray)),
                    area,
                );
            }
        }
    }

    fn draw_snapshot(&self, frame: &mut ratatui::Frame, area: Rect) {
        let ex = self.command.external();
        let snap = ex.get_system_snapshot();
        let json = serde_json::to_string_pretty(&snap).unwrap_or_else(|e| format!("serialization error: {}", e));
        let block = Block::default().borders(Borders::ALL).title("System Snapshot");
        frame.render_widget(
            Paragraph::new(json).block(block).wrap(Wrap { trim: false }),
            area,
        );
    }

    fn draw_providers(&self, frame: &mut ratatui::Frame, area: Rect) {
        let summaries = self.providers.get_summaries();
        let text = super::components::provider::render_providers(&summaries);
        let block = Block::default().borders(Borders::ALL).title("Providers");
        frame.render_widget(
            Paragraph::new(text).block(block).wrap(Wrap { trim: false }),
            area,
        );
    }

    // ── Input handling ─────────────────────────────────

    fn handle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') if self.input.is_empty() && key.modifiers == KeyModifiers::NONE => {
                self.should_quit = true;
            }
            KeyCode::Char('c') if key.modifiers == KeyModifiers::CONTROL => {
                self.should_quit = true;
            }
            KeyCode::Enter => self.submit_input(),
            KeyCode::Char(c) => self.input.push(c),
            KeyCode::Backspace => { self.input.pop(); }
            KeyCode::Tab => self.cycle_view_mode(),
            _ => {}
        }
    }

    fn cycle_view_mode(&mut self) {
        self.state.view_mode = match self.state.view_mode {
            ViewMode::Chat => ViewMode::Session,
            ViewMode::Session => ViewMode::Trace,
            ViewMode::Trace => ViewMode::Snapshot,
            ViewMode::Snapshot => ViewMode::Provider,
            ViewMode::Provider => ViewMode::Chat,
        };
    }

    fn submit_input(&mut self) {
        let raw = std::mem::take(&mut self.input);
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if trimmed.starts_with(':') {
            self.handle_system_command(&trimmed[1..]);
        } else {
            self.handle_chat_input(&trimmed);
        }
    }

    fn handle_system_command(&mut self, cmd: &str) {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts[0] {
            "quit" | "exit" => self.should_quit = true,
            "help" => {
                self.state.add_chat_entry(ChatRole::System,
                    ":help       Show this help\n:sessions   Browse sessions\n:traces     Browse traces\n:inspect <id>  Inspect a trace\n:snapshot   View raw system snapshot\n:providers  View provider status\n:chat       Switch to chat view\n:quit       Exit UI".to_string());
                self.state.set_view_mode(ViewMode::Chat);
            }
            "sessions" => self.state.set_view_mode(ViewMode::Session),
            "traces" => self.state.set_view_mode(ViewMode::Trace),
            "chat" => self.state.set_view_mode(ViewMode::Chat),
            "snapshot" => self.state.set_view_mode(ViewMode::Snapshot),
            "providers" => self.state.set_view_mode(ViewMode::Provider),
            "inspect" => {
                if parts.len() > 1 {
                    self.state.selected_trace_id = Some(parts[1..].join(" "));
                }
                self.state.set_view_mode(ViewMode::Trace);
            }
            _ => {
                self.state.add_chat_entry(ChatRole::System, format!("Unknown command: '{}'. :help for commands", cmd));
                self.state.set_view_mode(ViewMode::Chat);
            }
        }
    }

    fn handle_chat_input(&mut self, input: &str) {
        self.state.add_chat_entry(ChatRole::User, input.to_string());
        let ex = self.command.external();
        let intent = ModelEngine::parse_intent(input, &ex);

        if let Some(clarification) = ModelEngine::generate_clarification(&intent, &ex) {
            self.state.add_chat_entry(ChatRole::Model, clarification);
            return;
        }

        let snapshots = fetch_snapshots_for_intent(&intent, &ex);
        let response = ModelEngine::synthesize_response(&intent, snapshots);

        let label = match response.response_type {
            ResponseType::Answer => "",
            ResponseType::Clarification => "[clarification] ",
            ResponseType::Empty => "[empty] ",
        };
        self.state.add_chat_entry(ChatRole::Model, format!("{}{}", label, response.content));
    }
}

#[cfg(test)]
mod tests {
    // UiApp orchestrator is tested through its component pure functions.
    // The ratatui event loop and rendering require a terminal and are
    // tested manually through interactive use.
}
