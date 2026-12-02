//! # Phase M1 / M8 / M9 — Models Panel

use eframe::egui;

use crate::gui::state::UiState;

pub fn render(ui: &mut egui::Ui, _state: &mut UiState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Models");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(12.0);

        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(
                egui::RichText::new("No models connected.")
                    .color(egui::Color32::from_rgb(180, 150, 100))
                    .size(13.0),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Connect a model provider to enable execution. This feature will be available in a future update.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
        });
    });
}
