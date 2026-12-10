//! Small reusable settings gear icon drawn with egui primitives.
//!
//! Drawing the icon keeps the control crisp at all DPI scales and matches the
//! existing palette artwork without adding fonts, image files or dependencies.
use eframe::egui::{self, Color32, Painter, Rect, Stroke, Ui, Vec2};

pub(super) fn button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        ui.visuals().widgets.active.bg_fill
    } else if response.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    ui.painter().rect_filled(rect, 5.0, fill);
    ui.painter().rect_stroke(
        rect,
        5.0,
        ui.visuals().widgets.inactive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let glyph_color = ui.visuals().text_color();
    draw(ui.painter(), rect.shrink(5.5), glyph_color);
    response.on_hover_text("Settings")
}

fn draw(painter: &Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.34;
    let stroke = Stroke::new(1.7_f32, color);
    for tooth in 0..8 {
        let angle = std::f32::consts::TAU * tooth as f32 / 8.0;
        let (sin, cos) = angle.sin_cos();
        let direction = Vec2::new(cos, sin);
        let inner = center + direction * radius;
        let outer = center + direction * (radius + 2.2);
        painter.line_segment([inner, outer], stroke);
    }
    painter.circle_stroke(center, radius, stroke);
    painter.circle_filled(center, radius * 0.27, color);
}
