//! Modal object library for browsing and creating the available primitives.
//!
//! The previews use the same wireframes as the editor viewport. Selecting a
//! thumbnail only changes the library selection; Create adds the chosen object.
use super::{DARK, Editor, INK, LINE, PAPER, Palette, viewport};
use crate::{
    landscape::View,
    scene::{Camera, MAX_ITEMS, Object, Shape},
};
use eframe::egui::{self, Color32, Context, RichText, Stroke, Vec2};

impl Editor {
    pub(super) fn object_library(&mut self, ctx: &Context) {
        if !self.show_object_library {
            return;
        }
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("object_library")).show(ctx, |ui| {
            ui.set_min_width(580.0);
            ui.heading("Objects Library");
            ui.separator();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    preview(ui, self.library_shape, Vec2::splat(145.0), false);
                    ui.add_space(8.0);
                    ui.label(RichText::new("PRIMITIVES").strong().color(INK));
                    ui.label("All objects");
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.heading(self.library_shape.label());
                    ui.label(match self.library_shape {
                        Shape::Cusgon => "A platform with an adjustable number of sides.",
                        Shape::Torus => "A ring with an open center, lying in the X/Z plane.",
                        Shape::Bean => "A smooth, two-lobed organic shape.",
                        Shape::Disc => "A thin circular platform.",
                        _ => "A primitive object you can scale, rotate and materialize.",
                    });
                    ui.add_space(12.0);
                    egui::Grid::new("object_library_grid")
                        .spacing(Vec2::splat(8.0))
                        .show(ui, |ui| {
                            for (i, shape) in Shape::ALL
                                .into_iter()
                                .filter(|shape| *shape != Shape::Decagon)
                                .enumerate()
                            {
                                if preview(
                                    ui,
                                    shape,
                                    Vec2::splat(90.0),
                                    shape == self.library_shape,
                                )
                                .clicked()
                                {
                                    self.library_shape = shape;
                                }
                                if (i + 1) % 4 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if ui
                    .add_enabled(
                        self.scene.objects.len() < MAX_ITEMS,
                        egui::Button::new("Create Object"),
                    )
                    .clicked()
                {
                    self.add_object(self.library_shape);
                    self.palette = Palette::Objects;
                    close = true;
                }
                if self.scene.objects.len() >= MAX_ITEMS {
                    ui.label("Object limit reached.");
                }
            });
        });
        if response.should_close() || close {
            self.show_object_library = false;
        }
    }
}

/// Project the editor's object wireframe into a thumbnail without rendering a scene.
fn preview(ui: &mut egui::Ui, shape: Shape, size: Vec2, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, DARK);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(
            if selected { 2.0_f32 } else { 1.0_f32 },
            if selected {
                ui.visuals().selection.bg_fill
            } else {
                LINE
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mut object = Object::new(shape, [0.0, 0.0, 0.0]);
    object.rotation = [15.0, -25.0, 0.0];
    let camera = Camera {
        x: 0.0,
        y: 1.0,
        z: -6.0,
        pitch: -9.0,
        yaw: 0.0,
        fov: 40.0,
    };
    let view = View::new(camera);
    viewport::object_lines(&object, |a, b| {
        if let Some([a, b]) = view.project_line(a, b) {
            let center = rect.center() - egui::vec2(0.0, 5.0);
            let project = |p: [f32; 2]| center + egui::vec2(p[0], -p[1]) * (rect.height() * 0.38);
            painter.line_segment(
                [project(a), project(b)],
                Stroke::new(1.0_f32, Color32::from_rgb(185, 218, 159)),
            );
        }
    });
    if size.x < 100.0 {
        painter.text(
            rect.center_bottom() - egui::vec2(0.0, 9.0),
            egui::Align2::CENTER_CENTER,
            shape.label(),
            egui::FontId::proportional(10.0),
            PAPER,
        );
    }
    response.on_hover_text(shape.label())
}
