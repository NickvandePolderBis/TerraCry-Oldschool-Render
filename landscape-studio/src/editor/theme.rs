//! Editor colors, shared panel widgets and palette button artwork.
//!
//! Change this module to adjust the visual appearance of the editor controls.
use super::{DARK, INK, LINE, PANEL, PAPER, Palette};
use eframe::egui::{self, Color32, Context, Frame, Margin, RichText, Stroke, Ui};

pub(super) fn panel_frame(fill: Color32, x: i8, y: i8) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(x, y))
        .stroke(Stroke::new(1.0_f32, LINE))
}

pub(super) fn section(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .monospace()
            .strong()
            .color(INK)
            .size(12.0),
    );
    ui.separator();
}

pub(super) fn apply_theme(ctx: &Context, theme: super::home::AppTheme) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.faint_bg_color = Color32::from_rgb(178, 184, 170);
    visuals.extreme_bg_color = PAPER;
    visuals.selection.bg_fill = Color32::from_rgb(115, 145, 105);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(25, 39, 26));
    for (widget, fill) in [
        (
            &mut visuals.widgets.inactive,
            Color32::from_rgb(211, 211, 198),
        ),
        (
            &mut visuals.widgets.hovered,
            Color32::from_rgb(232, 231, 210),
        ),
        (
            &mut visuals.widgets.active,
            Color32::from_rgb(160, 181, 149),
        ),
        (&mut visuals.widgets.noninteractive, PANEL),
        (&mut visuals.widgets.open, Color32::from_rgb(215, 223, 201)),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, LINE);
        widget.fg_stroke = Stroke::new(1.0_f32, INK);
        widget.corner_radius = egui::CornerRadius::same(3);
    }
    match theme {
        super::home::AppTheme::Green => {}
        super::home::AppTheme::Blue => {
            visuals.selection.bg_fill = Color32::from_rgb(104, 139, 173);
            visuals.widgets.active.bg_fill = Color32::from_rgb(153, 183, 207);
            visuals.widgets.open.bg_fill = Color32::from_rgb(194, 215, 228);
        }
        super::home::AppTheme::Amber => {
            visuals.selection.bg_fill = Color32::from_rgb(177, 139, 76);
            visuals.widgets.active.bg_fill = Color32::from_rgb(214, 188, 140);
            visuals.widgets.open.bg_fill = Color32::from_rgb(230, 216, 183);
        }
    }
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(7.0, 4.0);
        style.spacing.slider_width = 91.0;
    });
}

pub(super) fn tool_button(ui: &mut Ui, tool: Palette, label: &str, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(78.0, 50.0), egui::Sense::click());
    let painter = ui.painter();
    let (top, bottom) = if active {
        (
            ui.visuals().widgets.open.bg_fill,
            ui.visuals().selection.bg_fill,
        )
    } else if response.hovered() {
        (
            Color32::from_rgb(243, 244, 224),
            Color32::from_rgb(178, 188, 171),
        )
    } else {
        (
            Color32::from_rgb(223, 225, 209),
            Color32::from_rgb(160, 169, 152),
        )
    };
    painter.rect_filled(rect.translate(egui::vec2(0.0, 1.0)), 4.0, DARK);
    let body = rect.shrink(1.0);
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (body.left_top(), top),
        (body.right_top(), top),
        (body.right_bottom(), bottom),
        (body.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    painter.line_segment(
        [body.left_top(), body.right_top()],
        Stroke::new(1.0_f32, PAPER),
    );
    if response.has_focus() {
        painter.rect_stroke(
            body.shrink(2.0),
            2.0,
            Stroke::new(1.0_f32, INK),
            egui::StrokeKind::Inside,
        );
    }
    let center = rect.center_top() + egui::vec2(0.0, 17.0);
    tool_icon(painter, center, tool);
    painter.text(
        rect.center_bottom() - egui::vec2(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace(11.0),
        INK,
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    response
}

fn tool_icon(painter: &egui::Painter, center: egui::Pos2, tool: Palette) {
    let point = |x, y| center + egui::vec2(x, y);
    let line = |points: &[[f32; 2]], color| {
        painter.add(egui::Shape::line(
            points.iter().map(|[x, y]| point(*x, *y)).collect(),
            Stroke::new(1.4_f32, color),
        ));
    };
    let polygon = |points: &[[f32; 2]], color| {
        painter.add(egui::Shape::convex_polygon(
            points.iter().map(|[x, y]| point(*x, *y)).collect(),
            color,
            Stroke::new(0.8_f32, DARK),
        ));
    };
    let outline = Stroke::new(1.0_f32, DARK);
    match tool {
        Palette::Terrain => {
            polygon(
                &[[-15., 9.], [-3., -10.], [8., 9.]],
                Color32::from_rgb(99, 130, 84),
            );
            polygon(
                &[[-3., -10.], [8., 9.], [15., 9.], [5., -2.]],
                Color32::from_rgb(65, 92, 63),
            );
            line(&[[-7., -4.], [-3., -9.], [0., -3.]], PAPER);
        }
        Palette::Objects => {
            let violet = Color32::from_rgb(125, 115, 145);
            polygon(
                &[[-11., -4.], [0., -11.], [11., -4.], [0., 2.]],
                Color32::from_rgb(166, 157, 181),
            );
            polygon(&[[-11., -4.], [0., 2.], [0., 12.], [-11., 6.]], violet);
            polygon(
                &[[0., 2.], [11., -4.], [11., 6.], [0., 12.]],
                Color32::from_rgb(95, 84, 121),
            );
        }
        Palette::Atmosphere => {
            let gold = Color32::from_rgb(153, 94, 37);
            for spoke in 0..8 {
                let (sine, cosine) = (spoke as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                line(
                    &[[cosine * 8., sine * 8.], [cosine * 12., sine * 12.]],
                    gold,
                );
            }
            painter.circle(center, 6.0_f32, Color32::from_rgb(227, 168, 75), outline);
            painter.circle_filled(point(-1.5, -2.), 2.0_f32, PAPER);
        }
        Palette::Water => {
            for y in [-7., 0., 7.] {
                let points: Vec<_> = (0..=24)
                    .map(|i| {
                        let x = i as f32 - 12.0;
                        [x, y + (x * 0.43).sin() * 2.25]
                    })
                    .collect();
                line(&points, Color32::from_rgb(47, 106, 125));
            }
        }
        Palette::Materials => {
            painter.circle(center, 10.5_f32, Color32::from_rgb(132, 80, 53), outline);
            painter.circle_filled(point(-2., -2.), 7.0_f32, Color32::from_rgb(171, 106, 69));
            painter.circle_filled(point(-4., -4.), 3.2_f32, Color32::from_rgb(234, 176, 113));
        }
        Palette::Camera => {
            let body = egui::Rect::from_min_max(point(-12., -7.), point(5., 8.));
            painter.rect(
                body,
                2.0,
                Color32::from_rgb(87, 107, 101),
                outline,
                egui::StrokeKind::Inside,
            );
            polygon(
                &[[5., -3.], [12., -7.], [12., 8.], [5., 4.]],
                Color32::from_rgb(116, 138, 126),
            );
            line(&[[-9., -4.], [1., -4.]], PAPER);
        }
        Palette::Output => {
            let screen = egui::Rect::from_min_max(point(-12., -10.), point(12., 6.));
            painter.rect(screen, 1.0, DARK, outline, egui::StrokeKind::Inside);
            painter.rect_filled(screen.shrink(2.0), 1.0, Color32::from_rgb(139, 179, 126));
            line(&[[-4., 10.], [4., 10.]], DARK);
            line(&[[0., 6.], [0., 10.]], DARK);
        }
    }
}
