//! Apply a `Theme` to an egui context (visuals, spacing, typography, radius).

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, TextStyle, Vec2};

use super::tokens::Theme;

pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let p = theme.palette;

    let mut style = (*ctx.global_style()).clone();

    // Visuals
    let mut v = style.visuals.clone();
    v.dark_mode = theme.is_dark();
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(theme.radius);
    v.widgets.hovered.corner_radius = CornerRadius::same(theme.radius);
    v.widgets.active.corner_radius = CornerRadius::same(theme.radius);
    v.widgets.inactive.corner_radius = CornerRadius::same(theme.radius);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.weak_text_color = Some(p.text_muted);
    v.override_text_color = None;

    // Widgets
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(theme.radius);

    v.widgets.inactive.bg_fill = p.panel_alt;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);

    v.widgets.hovered.bg_fill = p.panel_alt;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.border);

    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);

    style.visuals = v;

    // Typography
    let s = theme.font_scale;
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(20.0 * s));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0 * s));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.0 * s));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0 * s));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0 * s));

    // Spacing
    style.spacing.item_spacing = Vec2::new(theme.space, theme.space * 0.75);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.window_margin = Margin::symmetric((theme.space * 2.0) as i8, (theme.space * 2.0) as i8);
    style.spacing.interact_size = Vec2::new(theme.space * 4.0, theme.space * 3.0);

    ctx.set_global_style(style);
}

/// Convenience: blend a color toward transparent (for subtle fills).
pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}