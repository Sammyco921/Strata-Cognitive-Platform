use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke};

use crate::gui::control_surface::control_surface_state::{
    ActivityEntry, ActivityFilter, ControlSurfaceState,
};

pub fn render(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Activity");
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);

        render_toolbar(ui, surface);
        ui.add_space(8.0);

        render_timeline(ui, surface);
    });
}

fn render_toolbar(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    ui.horizontal(|ui| {
        let filters = [
            ("All", ActivityFilter::All),
            ("User", ActivityFilter::User(String::new())),
            ("Session", ActivityFilter::Session(String::new())),
            ("Action", ActivityFilter::Tool(String::new())),
            ("Status", ActivityFilter::Status(String::new())),
        ];

        let current_label = surface.activity_filter.label().to_string();
        egui::ComboBox::from_id_salt("filter_select")
            .selected_text(&current_label)
            .show_ui(ui, |ui| {
                for (label, filter) in &filters {
                    let is_active = surface.activity_filter.label() == *label;
                    if ui.selectable_label(is_active, *label).clicked() {
                        surface.activity_filter = match filter {
                            ActivityFilter::All => ActivityFilter::All,
                            ActivityFilter::User(_) => ActivityFilter::User(surface.filter_text.clone()),
                            ActivityFilter::Session(_) => ActivityFilter::Session(surface.filter_text.clone()),
                            ActivityFilter::Tool(_) => ActivityFilter::Tool(surface.filter_text.clone()),
                            ActivityFilter::Status(_) => ActivityFilter::Status(surface.filter_text.clone()),
                        };
                    }
                }
            });

        ui.add_space(8.0);

        let filter_width = ui.available_width() - 80.0;
        ui.add_sized(
            egui::Vec2::new(filter_width.max(60.0), 20.0),
            egui::TextEdit::singleline(&mut surface.filter_text)
                .hint_text("Filter activity..."),
        );

        ui.add_space(8.0);

        let auto_label = if surface.auto_follow { "Auto-Follow ON" } else { "Auto-Follow OFF" };
        if ui
            .add_sized(egui::Vec2::new(100.0, 20.0), egui::Button::new(auto_label))
            .clicked()
        {
            surface.auto_follow = !surface.auto_follow;
        }
    });
}

fn render_timeline(ui: &mut egui::Ui, surface: &mut ControlSurfaceState) {
    let auto_follow = surface.auto_follow;
    let events: Vec<_> = surface.filtered_events().into_iter().cloned().collect();

    if events.is_empty() {
        ui.add_space(20.0);
        ui.label(
            egui::RichText::new("No activity yet.")
                .color(egui::Color32::from_rgb(140, 140, 150)),
        );
        return;
    }

    let scroll = egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .stick_to_bottom(auto_follow);

    scroll.show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        for entry in &events {
            render_event_entry(ui, entry, surface);
            ui.add_space(4.0);
        }
    });
}

fn render_event_entry(ui: &mut egui::Ui, entry: &ActivityEntry, surface: &mut ControlSurfaceState) {
    let is_selected = surface
        .selected_event
        .as_ref()
        .map_or(false, |selected| selected.0 == entry.id);

    let outcome_color = match entry.outcome.as_str() {
        "completed" | "granted" => egui::Color32::from_rgb(80, 200, 80),
        "denied" | "failed" => egui::Color32::from_rgb(200, 80, 80),
        "pending" => egui::Color32::from_rgb(255, 200, 80),
        _ => egui::Color32::from_rgb(140, 140, 150),
    };

    let bg = if is_selected {
        egui::Color32::from_rgb(40, 45, 60)
    } else {
        egui::Color32::from_rgb(22, 22, 32)
    };

    let frame = Frame {
        fill: bg,
        inner_margin: Margin::symmetric(10, 8),
        corner_radius: CornerRadius::same(4),
        stroke: Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 40, 50)),
        ..Frame::default()
    };

    let response = frame
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&entry.summary)
                        .size(12.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(&entry.timestamp)
                            .color(egui::Color32::from_rgb(120, 120, 130))
                            .size(9.0),
                    );
                });
            });

            if is_selected {
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                let status_label = match entry.outcome.as_str() {
                    "completed" | "granted" => "Completed",
                    "denied" | "failed" => "Failed",
                    "pending" => "In Progress",
                    other => other,
                };
                ui.label(
                    egui::RichText::new(format!("Status: {}", status_label))
                        .color(outcome_color)
                        .size(11.0),
                );

                if !entry.details.is_empty() && entry.details != entry.summary {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(&entry.details)
                            .color(egui::Color32::from_rgb(180, 180, 190))
                            .size(11.0),
                    );
                }
            }
        })
        .response;

    if response.clicked() {
        let id = crate::gui::control_surface::control_surface_state::EventId(entry.id.clone());
        if is_selected {
            surface.selected_event = None;
        } else {
            surface.selected_event = Some(id);
        }
    }
}
