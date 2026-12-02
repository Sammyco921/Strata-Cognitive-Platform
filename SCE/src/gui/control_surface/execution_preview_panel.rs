use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke};

use crate::gui::control_surface::control_surface_state::{ControlSurfaceState, ExecutionPreview};

pub fn render(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Execution Preview");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);

        if surface.execution_previews.is_empty() {
            ui.label(
                egui::RichText::new("No pending actions. Send a command to preview what will run.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
            return;
        }

        for preview in &surface.execution_previews.clone() {
            render_preview_card(ui, &preview);
            ui.add_space(8.0);
        }
    });
}

fn render_preview_card(ui: &mut egui::Ui, preview: &ExecutionPreview) {
    let frame = Frame {
        fill: egui::Color32::from_rgb(22, 22, 32),
        inner_margin: Margin::symmetric(12, 10),
        corner_radius: CornerRadius::same(6),
        stroke: Stroke::new(1.0_f32, egui::Color32::from_rgb(45, 45, 55)),
        ..Frame::default()
    };

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        let steps = preview.estimated_steps.max(preview.task_graph_summary.len());
        ui.horizontal(|ui| {
            ui.strong("Task:");
            ui.label(
                egui::RichText::new(&preview.intent)
                    .color(egui::Color32::from_rgb(200, 200, 220))
                    .size(12.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} steps", steps))
                        .color(egui::Color32::from_rgb(120, 120, 140))
                        .size(10.0),
                );
            });
        });

        if !preview.task_graph_summary.is_empty() {
            ui.add_space(6.0);
            for (i, step) in preview.task_graph_summary.iter().enumerate() {
                ui.label(
                    egui::RichText::new(format!("  {}. {}", i + 1, step))
                        .color(egui::Color32::from_rgb(180, 180, 190))
                        .size(11.0),
                );
            }
        }

        if !preview.risk_flags.is_empty() {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            for flag in &preview.risk_flags {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("⚠")
                            .color(egui::Color32::from_rgb(255, 180, 50)),
                    );
                    ui.label(
                        egui::RichText::new(flag)
                            .color(egui::Color32::from_rgb(220, 180, 100)),
                    );
                });
            }
        }
    });
}
