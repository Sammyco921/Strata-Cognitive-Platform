//! # Phase M1 / M6 — Settings Panel

use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke};

use crate::gui::bridge::RuntimeBridge;
use crate::gui::state::UiState;

pub fn render(ui: &mut egui::Ui, state: &mut UiState, bridge: &mut RuntimeBridge) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Settings");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(12.0);

        section(ui, "Personalization", |ui| {
            ui.horizontal(|ui| {
                ui.label("Display Name:");
                ui.text_edit_singleline(&mut state.display_name);
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Preferred Language:");
                ui.text_edit_singleline(&mut state.preferred_language);
            });
        });

        ui.add_space(12.0);

        section(ui, "Models", |ui| {
            ui.label("No models configured.");
            ui.label(
                egui::RichText::new("Configure models in the Models panel.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
        });

        ui.add_space(12.0);

        section(ui, "Approvals", |ui| {
            ui.label("Approval management is available in the dashboard.");
            ui.label(
                egui::RichText::new("Configure approval modes for automatic or manual action confirmation.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
        });

        ui.add_space(12.0);

        // M6: Session & Authentication section
        section(ui, "Account", |ui| {
            ui.horizontal(|ui| {
                ui.label("User:");
                ui.colored_label(
                    egui::Color32::from_rgb(100, 200, 100),
                    &state.auth.user_id,
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Session:");
                let truncated = if state.auth.session_id.len() > 16 {
                    format!("{}...", &state.auth.session_id[..16])
                } else {
                    state.auth.session_id.clone()
                };
                ui.colored_label(
                    egui::Color32::from_rgb(140, 140, 150),
                    truncated,
                );
            });
            ui.add_space(8.0);
            if ui.button("Logout").clicked() {
                bridge.logout();
                state.reset_on_logout();
            }
        });
    });
}

fn section(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    let frame = Frame {
        fill: egui::Color32::from_rgb(25, 25, 35),
        inner_margin: Margin::symmetric(12, 10),
        corner_radius: CornerRadius::same(6),
        stroke: Stroke::new(1.0_f32, egui::Color32::from_rgb(45, 45, 55)),
        ..Frame::default()
    };

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.strong(title);
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);
        content(ui);
    });
}
