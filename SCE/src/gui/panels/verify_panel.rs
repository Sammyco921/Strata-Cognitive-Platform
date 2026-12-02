use eframe::egui::{self, Color32, Frame, Margin, Stroke};

use crate::verification::replay_diff::ReplayDiff;

/// Render a replay-diff verification result: reproducible badge + field diffs.
pub fn render_verify_panel(ui: &mut egui::Ui, diff: &ReplayDiff) {
    let frame = Frame {
        fill: Color32::from_rgb(24, 26, 34),
        inner_margin: Margin::symmetric(14, 12),
        corner_radius: egui::CornerRadius::same(8),
        stroke: Stroke::new(1.0_f32, Color32::from_rgb(50, 54, 68)),
        ..Frame::default()
    };

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            if diff.reproducible {
                ui.label(
                    egui::RichText::new("✓ REPRODUCIBLE")
                        .color(Color32::from_rgb(90, 200, 110))
                        .strong(),
                );
            } else {
                ui.label(
                    egui::RichText::new("⚠ DIVERGED")
                        .color(Color32::from_rgb(230, 120, 90))
                        .strong(),
                );
            }
            ui.label(
                egui::RichText::new(&diff.trace_id)
                    .color(Color32::from_rgb(150, 150, 165))
                    .size(11.0),
            );
        });

        if !diff.field_diffs.is_empty() {
            ui.add_space(6.0);
            ui.separator();
            for d in &diff.field_diffs {
                ui.label(
                    egui::RichText::new(format!("field: {}", d.path))
                        .color(Color32::from_rgb(220, 200, 140)),
                );
                ui.label(
                    egui::RichText::new(format!("  expected: {}", d.expected))
                        .color(Color32::from_rgb(150, 200, 150))
                        .size(11.0),
                );
                ui.label(
                    egui::RichText::new(format!("  actual:   {}", d.actual))
                        .color(Color32::from_rgb(220, 150, 150))
                        .size(11.0),
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_does_not_panic_reproducible() {
        let diff = ReplayDiff::reproducible("int_abc");
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(Default::default(), |ui| {
            render_verify_panel(ui, &diff);
        });
    }
}