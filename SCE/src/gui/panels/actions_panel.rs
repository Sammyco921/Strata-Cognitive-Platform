//! # Phase M1 — Actions Panel (Right Sidebar)

use eframe::egui;
use eframe::egui::{CornerRadius, Frame, Margin, Stroke};

use crate::gui::state::{Screen, UiState};

struct ActionButton {
    label: &'static str,
    icon: &'static str,
    target: Screen,
}

impl ActionButton {
    const fn new(label: &'static str, icon: &'static str, target: Screen) -> Self {
        ActionButton { label, icon, target }
    }
}

const ACTIONS: &[ActionButton] = &[
    ActionButton::new("Settings", "⚙", Screen::Settings),
    ActionButton::new("Memory", "🧠", Screen::Memory),
    ActionButton::new("Activity", "📊", Screen::Activity),
    ActionButton::new("Models", "🤖", Screen::Models),
    ActionButton::new("Control Surface", "🎛", Screen::ControlSurface),
];

pub fn render_actions_panel(ui: &mut egui::Ui, state: &mut UiState) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        ui.heading("Actions");
        ui.add_space(8.0);

        for action in ACTIONS {
            let is_active = state.active_screen == action.target;
            let bg = if is_active {
                egui::Color32::from_rgb(40, 50, 70)
            } else {
                egui::Color32::TRANSPARENT
            };

            let frame = Frame {
                fill: bg,
                inner_margin: Margin::symmetric(12, 10),
                corner_radius: CornerRadius::same(6),
                stroke: Stroke::NONE,
                ..Frame::default()
            };

            let response = frame
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(action.icon);
                        ui.label(action.label);
                    });
                })
                .response;

            if response.clicked() {
                state.navigate_to(action.target.clone());
            }

            ui.add_space(4.0);
        }
    });
}
