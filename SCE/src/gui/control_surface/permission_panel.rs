use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke, Vec2};

use crate::gui::control_surface::control_surface_state::{
    ControlSurfaceState, PermissionEvent, PermissionMode,
};

pub fn render(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Approvals");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);

        render_mode_toggles(ui, surface);
        ui.add_space(12.0);

        render_pending_section(ui, surface);
        ui.add_space(12.0);

        render_history_section(ui, surface);
    });
}

fn render_mode_toggles(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    section(ui, "Approval Mode", |ui| {
        ui.horizontal(|ui| {
            let modes = [
                PermissionMode::AutoSafe,
                PermissionMode::AskOnRisk,
                PermissionMode::Manual,
            ];
            for mode in modes {
                let is_active = surface.permission_mode == mode;
                let label = mode.label();
                if ui
                    .selectable_label(is_active, label)
                    .clicked()
                {
                    surface.permission_mode = mode;
                }
                ui.add_space(8.0);
            }
        });

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);

        let description = match surface.permission_mode {
            PermissionMode::AutoSafe => "Safe actions run automatically without asking.",
            PermissionMode::AskOnRisk => "Safe actions run automatically. Other actions need your approval.",
            PermissionMode::Manual => "Every action needs your approval before running.",
        };
        ui.label(
            egui::RichText::new(description)
                .color(egui::Color32::from_rgb(160, 160, 170))
                .size(11.0),
        );
    });
}

fn render_pending_section(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    if surface.pending_permissions.is_empty() {
        section(ui, "Pending Requests", |ui| {
            ui.label(
                egui::RichText::new("No pending permission requests.")
                    .color(egui::Color32::from_rgb(140, 140, 150)),
            );
        });
        return;
    }

    section(ui, &format!("Pending Requests ({})", surface.pending_permissions.len()), |ui| {
        for perm in &surface.pending_permissions.clone() {
            render_permission_request(ui, surface, perm);
            ui.add_space(6.0);
        }
    });
}

fn render_permission_request(ui: &mut egui::Ui, surface: &mut ControlSurfaceState, perm: &PermissionEvent) {
    let bg = match perm.permission_tier.as_str() {
        "system_critical" => egui::Color32::from_rgb(60, 30, 30),
        "user_confirmed" => egui::Color32::from_rgb(50, 45, 25),
        _ => egui::Color32::from_rgb(25, 35, 45),
    };

    let frame = Frame {
        fill: bg,
        inner_margin: Margin::symmetric(10, 8),
        corner_radius: CornerRadius::same(6),
        stroke: Stroke::new(1.0_f32, egui::Color32::from_rgb(55, 55, 65)),
        ..Frame::default()
    };

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.strong(&perm.tool_name);
        });

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(&perm.reason)
                .color(egui::Color32::from_rgb(180, 180, 190))
                .size(11.0),
        );

        if !perm.resource_pattern.is_empty() && perm.resource_pattern != "*" {
            ui.label(
                egui::RichText::new(format!("Target: {}", perm.resource_pattern))
                    .color(egui::Color32::from_rgb(140, 140, 150))
                    .size(10.0),
            );
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized(Vec2::new(80.0, 24.0), egui::Button::new("Approve"))
                .clicked()
            {
                surface.granted_permissions.push(perm.clone());
                surface.pending_permissions.retain(|p| p.request_id != perm.request_id);
            }
            if ui
                .add_sized(Vec2::new(80.0, 24.0), egui::Button::new("Deny"))
                .clicked()
            {
                surface.denied_permissions.push(perm.clone());
                surface.pending_permissions.retain(|p| p.request_id != perm.request_id);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(&perm.timestamp)
                        .color(egui::Color32::from_rgb(120, 120, 130))
                        .size(9.0),
                );
            });
        });
    });
}

fn render_history_section(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    let total_history = surface.granted_permissions.len() + surface.denied_permissions.len();
    if total_history == 0 {
        return;
    }

    section(ui, &format!("History ({} decisions)", total_history), |ui| {
        for perm in &surface.granted_permissions {
            render_history_entry(ui, perm, true);
            ui.add_space(4.0);
        }
        for perm in &surface.denied_permissions {
            render_history_entry(ui, perm, false);
            ui.add_space(4.0);
        }
    });
}

fn render_history_entry(ui: &mut egui::Ui, perm: &PermissionEvent, granted: bool) {
    let (label, color) = if granted {
        ("Approved", egui::Color32::from_rgb(80, 200, 80))
    } else {
        ("Declined", egui::Color32::from_rgb(200, 80, 80))
    };

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(color).size(10.0));
        ui.label(
            egui::RichText::new(&perm.tool_name)
                .size(11.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(&perm.timestamp)
                    .color(egui::Color32::from_rgb(120, 120, 130))
                    .size(9.0),
            );
        });
    });
}

fn section(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    let frame = Frame {
        fill: egui::Color32::from_rgb(22, 22, 32),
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
