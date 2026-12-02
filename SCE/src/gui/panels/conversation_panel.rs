use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke, Vec2};

use crate::gui::bridge::RuntimeBridge;
use crate::gui::control_surface::control_surface_state::{
    ControlSurfaceState, ExecutionPreview, PendingExecution, PermissionMode,
};
use crate::gui::state::{ChatSession, Message, MessageRole, Screen, UiState};
use crate::gui::theme::Theme;

pub fn render_conversation_panel(
    ui: &mut egui::Ui,
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    control_surface: &mut ControlSurfaceState,
    theme: &Theme,
) {
    ui.vertical(|ui| {
        if let Some(chat) = state.active_chat().cloned() {
            render_conversation_header(ui, &chat.title, state, theme);
            render_onboarding_banner(ui, state, &chat.messages, theme);
            render_processing_indicator(ui, state, theme);

            let scroll = egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .stick_to_bottom(true);
            scroll.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add_space(6.0);
                for msg in &chat.messages {
                    render_message(ui, msg, theme);
                    ui.add_space(4.0);
                }
                ui.add_space(6.0);
            });
        } else {
            render_processing_indicator(ui, state, theme);
            render_empty_conversation(ui, state, bridge, control_surface, theme);
        }

        if let Some(pending) = control_surface.pending_execution.take() {
            render_execution_preview_dialog(ui, state, bridge, control_surface, pending, theme);
        } else {
            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            render_input_area(ui, state, bridge, control_surface, theme);
        }
    });
}

fn render_conversation_header(ui: &mut egui::Ui, title: &str, state: &UiState, theme: &Theme) {
    let p = theme.palette;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.heading(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(&state.connection_status)
                    .color(p.ok)
                    .size(11.0),
            );
            ui.add_space(8.0);
            if state.active_model != "None" {
                ui.label(
                    egui::RichText::new(&state.active_model)
                        .color(p.text_muted)
                        .size(11.0),
                );
            }
        });
    });
    ui.add_space(4.0);
    ui.separator();
}

fn render_onboarding_banner(ui: &mut egui::Ui, state: &mut UiState, messages: &[Message], theme: &Theme) {
    let p = theme.palette;
    if state.onboarding_first_run && !state.onboarding_completion_shown && !messages.is_empty() {
        let banner = Frame {
            fill: p.panel_alt,
            inner_margin: Margin::symmetric(12, 10),
            corner_radius: CornerRadius::same(theme.radius),
            stroke: Stroke::new(1.0_f32, p.border),
            ..Frame::default()
        };
        banner.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("You ran your first task!").color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Complete Onboarding").clicked() {
                        state.onboarding = crate::gui::state::OnboardingState::Completed;
                        state.onboarding_completion_shown = true;
                        state.onboarding_first_run = false;
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
}

fn render_processing_indicator(ui: &mut egui::Ui, state: &mut UiState, theme: &Theme) {
    let p = theme.palette;
    if state.processing.active {
        let frame = Frame {
            fill: p.panel_alt,
            inner_margin: Margin::symmetric(12, 10),
            corner_radius: CornerRadius::same(theme.radius),
            stroke: Stroke::new(1.0_f32, p.border),
            ..Frame::default()
        };
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&state.processing.message)
                        .color(p.text),
                );
                if state.processing.total_steps > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "Step {}/{}",
                            state.processing.step_index + 1,
                            state.processing.total_steps
                        ))
                        .color(p.text_muted)
                        .size(11.0),
                    );
                }
            });
        });
        ui.add_space(8.0);
    }
}

fn render_execution_preview_dialog(
    ui: &mut egui::Ui,
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    _control_surface: &mut ControlSurfaceState,
    pending: PendingExecution,
    theme: &Theme,
) {
    let p = theme.palette;
    let frame = Frame {
        fill: p.panel,
        inner_margin: Margin::symmetric(16, 12),
        corner_radius: CornerRadius::same(theme.radius + 2),
        stroke: Stroke::new(1.0_f32, p.border),
        ..Frame::default()
    };

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.heading("Confirm Action");
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        ui.strong("This will:");
        ui.add_space(4.0);

        let steps = if pending.preview.estimated_steps > 0 {
            pending.preview.estimated_steps
        } else {
            pending.preview.task_graph_summary.len().max(1)
        };
        ui.label(
            egui::RichText::new(format!("{} step(s) to complete your request", steps))
                .color(p.text),
        );

        if !pending.preview.risk_flags.is_empty() {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.strong("Warnings:");
            for flag in &pending.preview.risk_flags {
                ui.label(
                    egui::RichText::new(format!("  {}", flag))
                        .color(p.warn),
                );
            }
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized(Vec2::new(100.0, 30.0), egui::Button::new("Confirm").fill(p.accent))
                .clicked()
            {
                execute_send_with_preview(state, bridge, &pending.text, theme);
            }
            if ui
                .add_sized(Vec2::new(100.0, 30.0), egui::Button::new("Cancel").fill(p.panel_alt))
                .clicked()
            {
            }
        });
    });
}

fn render_input_area(
    ui: &mut egui::Ui,
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    control_surface: &mut ControlSurfaceState,
    theme: &Theme,
) {
    let p = theme.palette;
    ui.horizontal(|ui| {
        let input_width = ui.available_width() - 90.0;
        let mut input = state.input_text.clone();
        let is_processing = state.processing.active;

        let text_id = egui::Id::new("chat_msg_input");
        if state.focus_input {
            ui.memory_mut(|m| m.request_focus(text_id));
            state.focus_input = false;
        }
        let had_focus = ui.memory(|m| m.has_focus(text_id));

        let mut submit = false;
        if had_focus && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            submit = true;
        }

        let response = ui.add_enabled_ui(!is_processing, |ui| {
            ui.add_sized(
                Vec2::new(input_width, 40.0),
                egui::TextEdit::multiline(&mut input)
                    .id(text_id)
                    .hint_text("Ask Strata to do something...")
                    .desired_rows(1)
                    .background_color(p.panel_alt),
            )
        });

        if !is_processing {
            let enter_pressed = submit
                || (response.inner.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !ui.input(|i| i.modifiers.shift));

            if enter_pressed && !input.trim().is_empty() {
                handle_send(state, bridge, control_surface, input.trim(), theme);
                input.clear();
            }
            state.input_text = input;
        }

        ui.add_space(4.0);

        let send_label = if is_processing { "..." } else { "Send" };
        if ui
            .add_sized(Vec2::new(48.0, 34.0), egui::Button::new(send_label).fill(p.accent))
            .clicked()
            && !is_processing
        {
            let text = state.input_text.clone();
            if !text.trim().is_empty() {
                handle_send(state, bridge, control_surface, text.trim(), theme);
            }
        }

        let gear = egui::Button::new("Settings").frame(false).min_size(egui::vec2(64.0, 28.0));
        if ui.add(gear).clicked() {
            state.show_settings = !state.show_settings;
        }
    });
}

fn handle_send(
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    control_surface: &mut ControlSurfaceState,
    text: &str,
    theme: &Theme,
) {
    let needs_confirm = matches!(control_surface.permission_mode, PermissionMode::Manual);

    if needs_confirm {
        let preview = crate::gui::control_surface::integration::preview_execution(bridge, text)
            .unwrap_or_else(|| ExecutionPreview {
                intent: text.to_string(),
                capability_match: None,
                task_graph_summary: vec![],
                risk_flags: vec![],
                estimated_steps: 0,
                permission_tier: "unknown".to_string(),
            });
        control_surface.pending_execution = Some(PendingExecution {
            text: text.to_string(),
            preview,
        });
        return;
    }

    execute_send(state, bridge, text, theme);
}

fn execute_send(state: &mut UiState, bridge: &mut RuntimeBridge, text: &str, theme: &Theme) {
    if state.selected_chat_index.is_none() {
        state.chat_sessions.push(ChatSession::new("New Conversation"));
        state.selected_chat_index = Some(state.chat_sessions.len() - 1);
        state.active_screen = Screen::Conversation;
    }

    let chat_id = state.selected_chat_index.unwrap_or(0);

    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user(text, &crate::gui::state::now_timestamp()));
    }

    state.processing = crate::gui::state::ProcessingState::processing(4);
    state.processing.message = "Task received. Preparing execution...".into();

    if let Some(active) = state.active_chat_mut() {
        active.messages.push(
            Message::assistant("Task received. Preparing execution...", &crate::gui::state::now_timestamp()),
        );
    }

    state.input_text.clear();

    // External, non-deterministic path: a connected model handles free-form
    // natural language. Recognized commands (cpu, memory, help, …) stay on the
    // deterministic kernel pipeline. The model path never touches the kernel or
    // any hashed snapshot, so determinism guarantees are preserved.
    let provider = state
        .providers
        .iter()
        .find(|p| p.connected && p.enabled)
        .cloned();

    let mut handled_externally = false;
    if let Some(provider) = provider {
        if !crate::runtime::intent_adapter::is_recognized_command(text) {
            match crate::gui::models::complete(&provider, text) {
                Ok(reply) => {
                    if let Some(active) = state.active_chat_mut() {
                        if let Some(last) = active.messages.last_mut() {
                            last.content = reply;
                        }
                    }
                    handled_externally = true;
                }
                Err(_) => {
                    // Fall through to the deterministic pipeline below.
                }
            }
        }
    }

    let mut trace_output = None;
    if !handled_externally {
        let (response_text, trace) = bridge.send_user_message_with_trace(text, chat_id);
        trace_output = trace;

        if let Some(active) = state.active_chat_mut() {
            if let Some(last) = active.messages.last_mut() {
                if response_text.contains("error") || response_text.contains("failed") || response_text.contains("Error") {
                    last.content = format!(
                        "The task could not be completed. Please try again or choose a simpler action.\n\n{}",
                        response_text
                    );
                } else {
                    last.content = response_text;
                }
            }
        }
    }

    if let Some(output) = trace_output {
        let trace_summary = format_trace(&output);
        if let Some(active) = state.active_chat_mut() {
            active.messages.push(Message::assistant(&trace_summary, &crate::gui::state::now_timestamp()));
        }
    }

    let _ = theme;
    state.processing = crate::gui::state::ProcessingState::idle();
    crate::gui::persistence::save_chats(&state.chat_sessions);
}

fn execute_send_with_preview(state: &mut UiState, bridge: &mut RuntimeBridge, text: &str, theme: &Theme) {
    if state.selected_chat_index.is_none() {
        state.chat_sessions.push(ChatSession::new("New Conversation"));
        state.selected_chat_index = Some(state.chat_sessions.len() - 1);
        state.active_screen = Screen::Conversation;
    }

    let chat_id = state.selected_chat_index.unwrap_or(0);

    if let Some(active) = state.active_chat_mut() {
        active.messages.push(Message::user(text, &crate::gui::state::now_timestamp()));
    }

    state.processing = crate::gui::state::ProcessingState::processing(4);
    state.processing.message = "Task received. Preparing execution...".into();

    state.input_text.clear();

    let response_text = bridge.send_user_message(text, chat_id);

    if let Some(active) = state.active_chat_mut() {
        if let Some(last) = active.messages.last_mut() {
            *last = Message::assistant(&response_text, &crate::gui::state::now_timestamp());
        } else {
            active.messages.push(Message::assistant(&response_text, &crate::gui::state::now_timestamp()));
        }
    }

    let _ = theme;
    state.processing = crate::gui::state::ProcessingState::idle();
    crate::gui::persistence::save_chats(&state.chat_sessions);
}

fn render_message(ui: &mut egui::Ui, msg: &Message, theme: &Theme) {
    let p = theme.palette;
    let is_user = msg.role == MessageRole::User;
    let is_trace = msg.content.starts_with("Reasoning trace:");
    let is_error = msg.content.contains("could not be completed")
        || (msg.content.contains("error") && !is_user);

    let (bg, txt, align) = if is_user {
        (p.user_bubble, p.on_accent, egui::Layout::right_to_left(egui::Align::TOP))
    } else if is_error {
        (p.panel_alt, p.danger, egui::Layout::left_to_right(egui::Align::TOP))
    } else if is_trace {
        (p.panel_alt, p.text_muted, egui::Layout::left_to_right(egui::Align::TOP))
    } else {
        (p.assistant_bubble, p.text, egui::Layout::left_to_right(egui::Align::TOP))
    };

    let max_width = ui.available_width() * 0.8;
    ui.with_layout(align, |ui| {
        let frame = Frame {
            fill: bg,
            inner_margin: Margin::symmetric(11, 8),
            corner_radius: CornerRadius::same(theme.radius),
            stroke: Stroke::new(1.0_f32, p.border),
            ..Frame::default()
        };
        frame.show(ui, |ui| {
            ui.set_max_width(max_width);
            ui.label(egui::RichText::new(&msg.content).color(txt));
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(&msg.timestamp)
                    .color(p.text_muted)
                    .size(10.0),
            );
        });
    });
}

fn render_empty_conversation(
    ui: &mut egui::Ui,
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    control_surface: &mut ControlSurfaceState,
    theme: &Theme,
) {
    let p = theme.palette;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.2);
        ui.heading("Ask Strata");
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Ready to help. Try a task to get started.")
                .size(15.0)
                .color(p.text),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Type a message or choose an example below.")
                .color(p.text_muted),
        );
        ui.add_space(14.0);

        let suggestions = [
            ("Check system performance", "How is my system running?"),
            ("List running applications", "What apps are open?"),
            ("Analyze memory usage", "Show me my memory usage"),
        ];
        for (label, prompt) in &suggestions {
            let frame = Frame {
                fill: p.panel_alt,
                inner_margin: Margin::symmetric(14, 9),
                corner_radius: CornerRadius::same(theme.radius),
                stroke: Stroke::new(1.0_f32, p.border),
                ..Frame::default()
            };
            let response = frame.show(ui, |ui| {
                ui.set_min_width(300.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(*label).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("Try").color(p.accent).size(11.0));
                    });
                });
            });
            if response.response.clicked() {
                let index = state.chat_sessions.len();
                state.chat_sessions.push(ChatSession::new(label));
                state.selected_chat_index = Some(index);
                state.active_screen = Screen::Conversation;
                handle_send(state, bridge, control_surface, prompt, theme);
            }
            ui.add_space(6.0);
        }
    });
}

fn format_trace(output: &crate::cognition::system::types::CognitionSystemOutput) -> String {
    use crate::cognition::trace::stream::{build_trace_steps, TraceStep};

    let steps = build_trace_steps(output);
    let mut lines = vec!["Reasoning trace:".to_string()];

    for step in &steps {
        let line = match step {
            TraceStep::IntentClassified { intent_type, confidence } => {
                format!("  - Classified intent: {:?} (confidence {:.2})", intent_type, confidence)
            }
            TraceStep::EventsProposed { count } => {
                format!("  - Proposed {} event(s)", count)
            }
            TraceStep::PolicyEvaluated { approved, rejected, deferred } => {
                format!("  - Policy: {} approved, {} rejected, {} deferred", approved, rejected, deferred)
            }
            TraceStep::PlanBuilt { command_count } => {
                format!("  - Built plan with {} command(s)", command_count)
            }
            TraceStep::CommandExecuting { command_id, command_type } => {
                format!("  - Executing {} ({})", command_id, command_type)
            }
            TraceStep::CommandExecuted { command_id, success } => {
                format!("  - Command {} {}", command_id, if *success { "succeeded" } else { "failed" })
            }
            TraceStep::CoherenceChecked { score, is_valid } => {
                format!("  - Coherence: score {:.2}, valid={}", score, is_valid)
            }
            TraceStep::MemoryUpdated { update_counter } => {
                format!("  - Memory updated (counter {})", update_counter)
            }
            TraceStep::GoalEvaluated { goal_id, satisfied } => {
                format!("  - Goal {}: {}", goal_id, if *satisfied { "satisfied" } else { "pending" })
            }
            TraceStep::ExecutiveDecided { selected_goal } => {
                match selected_goal {
                    Some(g) => format!("  - Executive selected goal: {}", g),
                    None => "  - Executive: no goal selected".to_string(),
                }
            }
            TraceStep::Complete { trace_id } => {
                format!("  - Complete (trace {})", trace_id)
            }
        };
        lines.push(line);
    }

    lines.join("\n")
}