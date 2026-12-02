//! Icon drawing without emoji.
//!
//! Each `Icon` maps to a native SF Symbol name (used by `native/symbols.swift`
//! to rasterize PNGs for production builds). In this build we draw a clean
//! vector fallback with egui's painter so the UI never shows tofu or emoji.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    NewChat,
    Chat,
    Activity,
    Memory,
    Models,
    Settings,
    Theme,
    Send,
    Verify,
}

impl Icon {
    /// SF Symbol name consumed by the Swift renderer.
    pub fn symbol_name(&self) -> &'static str {
        match self {
            Icon::NewChat => "plus",
            Icon::Chat => "bubble.left",
            Icon::Activity => "bolt",
            Icon::Memory => "internaldrive",
            Icon::Models => "cube",
            Icon::Settings => "gear",
            Icon::Theme => "circle.lefthalf.filled",
            Icon::Send => "arrow.up",
            Icon::Verify => "checkmark.seal",
        }
    }
}

/// Draw `icon` centered in a `size`×`size` box at the current cursor, in `color`.
/// Returns the occupied rect.
pub fn draw(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> Rect {
    let (resp, painter) = ui.allocate_painter(Vec2::splat(size), egui::Sense::hover());
    let rect = resp.rect;
    draw_in(&painter, rect, icon, color);
    rect
}

/// Draw `icon` inside `rect` using an existing painter (for badges and overlays).
pub fn draw_in(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new(1.6_f32, color);

    match icon {
        Icon::NewChat => {
            painter.line_segment([Pos2::new(c.x - s * 0.28, c.y), Pos2::new(c.x + s * 0.28, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.28), Pos2::new(c.x, c.y + s * 0.28)], stroke);
        }
        Icon::Send => {
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.28), Pos2::new(c.x, c.y - s * 0.28)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.28), Pos2::new(c.x - s * 0.22, c.y - s * 0.06)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.28), Pos2::new(c.x + s * 0.22, c.y - s * 0.06)], stroke);
        }
        Icon::Chat => {
            painter.rect(rect.shrink(s * 0.18), 6.0, Color32::TRANSPARENT, stroke, egui::StrokeKind::Middle);
        }
        Icon::Memory => {
            painter.rect(
                Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.16), Vec2::new(s * 0.6, s * 0.22)),
                3.0,
                Color32::TRANSPARENT,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect(
                Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.16), Vec2::new(s * 0.6, s * 0.22)),
                3.0,
                Color32::TRANSPARENT,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Activity => {
            let pts = [
                Pos2::new(c.x + s * 0.08, c.y - s * 0.3),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.02),
                Pos2::new(c.x - s * 0.02, c.y + s * 0.02),
                Pos2::new(c.x - s * 0.08, c.y + s * 0.3),
                Pos2::new(c.x + s * 0.22, c.y - s * 0.02),
                Pos2::new(c.x + s * 0.02, c.y - s * 0.02),
            ];
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], stroke);
            }
            painter.line_segment([pts[5], pts[0]], stroke);
        }
        Icon::Models => {
            let top = Pos2::new(c.x, c.y - s * 0.28);
            let l = Pos2::new(c.x - s * 0.28, c.y - s * 0.08);
            let r = Pos2::new(c.x + s * 0.28, c.y - s * 0.08);
            let bl = Pos2::new(c.x - s * 0.28, c.y + s * 0.2);
            let br = Pos2::new(c.x + s * 0.28, c.y + s * 0.2);
            let b = Pos2::new(c.x, c.y + s * 0.3);
            for seg in [[top, l], [top, r], [l, bl], [r, br], [bl, b], [br, b], [l, r]] {
                painter.line_segment([seg[0], seg[1]], stroke);
            }
        }
        Icon::Settings => {
            painter.circle_stroke(c, s * 0.16, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::TAU / 8.0;
                let p1 = Pos2::new(c.x + a.cos() * s * 0.24, c.y + a.sin() * s * 0.24);
                let p2 = Pos2::new(c.x + a.cos() * s * 0.34, c.y + a.sin() * s * 0.34);
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Theme => {
            painter.circle_stroke(c, s * 0.3, stroke);
            // filled left half
            let shape = egui::epaint::CircleShape {
                center: c,
                radius: s * 0.3,
                fill: color,
                stroke: egui::Stroke::NONE,
            };
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(c, color);
            let steps = 24;
            for i in 0..=steps {
                let a = std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / steps as f32;
                mesh.colored_vertex(Pos2::new(c.x + a.cos() * s * 0.3, c.y + a.sin() * s * 0.3), color);
            }
            for i in 1..=steps {
                mesh.add_triangle(0, i as u32, i as u32 + 1);
            }
            let _ = shape;
            painter.add(mesh);
        }
        Icon::Verify => {
            painter.circle_stroke(c, s * 0.3, stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.12, c.y), Pos2::new(c.x - s * 0.02, c.y + s * 0.1)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.02, c.y + s * 0.1), Pos2::new(c.x + s * 0.14, c.y - s * 0.1)], stroke);
        }
    }
}