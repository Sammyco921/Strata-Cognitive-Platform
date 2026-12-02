//! # Left Sidebar — New Chat + conversation history.

use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke, Vec2};

use crate::gui::bridge::RuntimeBridge;
use crate::gui::state::UiState;
use crate::gui::theme::Theme;

pub fn render_chats_panel(ui: &mut egui::Ui, state: &mut UiState, bridge: &mut RuntimeBridge, theme: &Theme) {
    let p = theme.palette;
    ui.add_space(8.0);

    // New Chat button (top-left, replaces any logo/brand mark).
    let resp = ui.add_sized(
        Vec2::new(ui.available_width(), 36.0),
        egui::Button::new("+  New Chat")
            .fill(p.accent)
            .stroke(Stroke::NONE),
    );
    if resp.clicked() {
        state.new_chat();
        // Register the backend session up front so the first message has a
        // valid session to run under.
        let index = state.selected_chat_index.unwrap_or(0);
        bridge.register_chat(index);
        crate::gui::persistence::save_chats(&state.chat_sessions);
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let count = state.chat_sessions.len();
            for i in (0..count).rev() {
                let is_active = state.selected_chat_index == Some(i);
                let session = &state.chat_sessions[i];
                let preview = session
                    .messages
                    .last()
                    .map(|m| m.content.as_str())
                    .unwrap_or("No messages yet");

                let bg = if is_active { p.panel } else { egui::Color32::TRANSPARENT };
                let frame = Frame {
                    fill: bg,
                    inner_margin: Margin::symmetric(9, 7),
                    corner_radius: CornerRadius::same(theme.radius),
                    stroke: if is_active {
                        Stroke::new(1.0_f32, p.border)
                    } else {
                        Stroke::NONE
                    },
                    ..Frame::default()
                };

                let response = frame
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(&session.title)
                                .strong()
                                .color(p.text),
                        );
                        ui.label(
                            egui::RichText::new(preview)
                                .color(p.text_muted)
                                .size(12.0),
                        );
                    })
                    .response;

                if response.clicked() {
                    state.select_chat(i);
                }
                ui.add_space(1.0);
            }
        });
}