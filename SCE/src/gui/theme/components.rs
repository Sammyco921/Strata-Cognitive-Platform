//! Reusable, token-driven widgets. Replaces copy-pasted Frame/RGB literals.

use eframe::egui::{self, Align, CornerRadius, Frame, Layout, Margin, Stroke, Vec2};

use super::tokens::Theme;

pub fn card(theme: &Theme, fill: egui::Color32, _content: impl FnOnce(&mut egui::Ui)) -> Frame {
    Frame {
        fill,
        inner_margin: Margin::symmetric(12, 10),
        corner_radius: CornerRadius::same(theme.radius),
        stroke: Stroke::new(1.0_f32, theme.palette.border),
        ..Frame::default()
    }
}

pub fn section_header(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.add_space(theme.space);
    ui.label(egui::RichText::new(title).strong().color(theme.palette.text));
    ui.add_space(theme.space * 0.5);
    ui.separator();
    ui.add_space(theme.space * 0.5);
}

pub fn primary_button(ui: &mut egui::Ui, theme: &Theme, label: &str) -> egui::Response {
    ui.add_sized(
        Vec2::new(ui.available_width(), 36.0),
        egui::Button::new(label)
            .fill(theme.palette.accent)
            .stroke(Stroke::NONE),
    )
}

pub fn filled_button(ui: &mut egui::Ui, theme: &Theme, label: &str, width: f32) -> egui::Response {
    let _ = theme;
    ui.add_sized(Vec2::new(width, 34.0), egui::Button::new(label))
}

pub fn secondary_button(ui: &mut egui::Ui, theme: &Theme, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(label)
            .fill(theme.palette.panel_alt)
            .stroke(Stroke::new(1.0_f32, theme.palette.border)),
    )
}

pub fn ghost_button(ui: &mut egui::Ui, theme: &Theme, label: &str) -> egui::Response {
    let _ = theme;
    ui.add(egui::Button::new(label).frame(false))
}

pub fn danger_button(ui: &mut egui::Ui, theme: &Theme, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(label)
            .fill(theme.palette.danger)
            .stroke(Stroke::NONE),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Ok,
    Warn,
    Danger,
    Neutral,
}

pub fn badge(ui: &mut egui::Ui, theme: &Theme, label: &str, kind: BadgeKind) {
    let (fg, bg) = match kind {
        BadgeKind::Ok => (theme.palette.ok, theme.palette.panel_alt),
        BadgeKind::Warn => (theme.palette.warn, theme.palette.panel_alt),
        BadgeKind::Danger => (theme.palette.danger, theme.palette.panel_alt),
        BadgeKind::Neutral => (theme.palette.text_muted, theme.palette.panel_alt),
    };
    Frame {
        fill: bg,
        inner_margin: Margin::symmetric(8, 2),
        corner_radius: CornerRadius::same(theme.radius),
        stroke: Stroke::new(1.0_f32, theme.palette.border),
        ..Frame::default()
    }
    .show(ui, |ui| {
        ui.label(egui::RichText::new(label).color(fg).size(11.0));
    });
}

/// A full-width primary CTA with an optional leading glyph (text, not emoji).
pub fn cta(ui: &mut egui::Ui, theme: &Theme, glyph: &str, label: &str) -> egui::Response {
    ui.add_sized(
        Vec2::new(ui.available_width(), 38.0),
        egui::Button::new(format!("{}  {}", glyph, label))
            .fill(theme.palette.accent)
            .stroke(Stroke::NONE),
    )
    .on_hover_text(label)
}

/// Right-aligned row helper.
pub fn right_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}