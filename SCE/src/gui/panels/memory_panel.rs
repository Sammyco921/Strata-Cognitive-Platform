//! # Phase M1 / M8 / M9 — Memory Panel

use eframe::egui;
use eframe::egui::Vec2;

use crate::gui::state::UiState;

pub fn render(ui: &mut egui::Ui, _state: &mut UiState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Memory");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(12.0);

        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(
                egui::RichText::new("System is learning.")
                    .color(egui::Color32::from_rgb(100, 180, 200))
                    .size(13.0),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("No stored memory yet. Run tasks to build context and preferences over time.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
            ui.add_space(16.0);
            if ui
                .add_sized(Vec2::new(180.0, 32.0), egui::Button::new("Run a task"))
                .clicked()
            {
                // Placeholder
            }
        });
    });
}
