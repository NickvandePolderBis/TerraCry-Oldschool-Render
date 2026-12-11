//! Scene viewport painting, selection, terrain sculpting and camera navigation.
//! Settings block viewport input while leaving the scene visible behind the modal.
use super::{DARK, Editor, GREEN, LINE, PAPER, Palette, ViewMode, panel_frame};
use crate::{
    landscape::{ObjectTransform, Renderer, Vec3, View},
    scene::{GRID_SIZE, GRID_SPAN, Object, Shape, X_MIN, Z_MIN},
};
use eframe::egui::{
    self, Color32, Context, CursorIcon, Key, Pos2, Rect, RichText, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};

const VIEW_BG: Color32 = Color32::from_rgb(28, 35, 31);
const TERRAIN_LINES: Color32 = Color32::from_rgb(112, 147, 98);
const WATER_LINES: Color32 = Color32::from_rgb(77, 134, 140);

impl Editor {
    pub(super) fn viewport(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(panel_frame(DARK, 9, 8))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("WORKING VIEW")
                            .monospace()
                            .strong()
                            .color(PAPER),
                    );
                    ui.add_space(6.0);
                    for (value, label) in [
                        (ViewMode::Rendered, "Rendered"),
                        (ViewMode::Wireframe, "Wireframe"),
                        (ViewMode::Heightmap, "Heightmap"),
                    ] {
                        let button = egui::Button::new(label).selected(self.mode == value);
                        if ui.add(button).clicked() {
                            self.mode = value;
                            if value == ViewMode::Heightmap {
                                self.palette = Palette::Terrain;
                            }
                        }
                    }
                });
                ui.add_space(4.0);
                let available = ui.available_size() - vec2(0.0, 27.0);
                let (well, _) =
                    ui.allocate_exact_size(available.max(vec2(1.0, 1.0)), Sense::hover());
                ui.painter().rect_filled(well, 0.0, VIEW_BG);
                ui.painter().rect_stroke(
                    well,
                    0.0,
                    Stroke::new(1.0_f32, LINE),
                    egui::StrokeKind::Inside,
                );

                if self.mode == ViewMode::Heightmap {
                    let map = fit(well.shrink(12.0), Vec2::splat(1.0));
                    self.sculpt_view(ui, map);
                } else {
                    self.last_brush = None;
                    let rect = fit(
                        well.shrink(9.0),
                        vec2(self.scene.width as f32, self.scene.height as f32),
                    );
                    self.camera_view(ui, rect);
                }

                ui.add_space(4.0);
                let hint = if self.mode == ViewMode::Heightmap {
                    "Drag to sculpt • Shift reverses the brush"
                } else {
                    "Click to select • Drag to aim • WASD move • Ctrl+WASD orbit • Scroll zoom"
                };
                ui.label(RichText::new(hint).monospace().color(PAPER).size(11.0));
            });
    }

    fn camera_view(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui
            .interact(rect, ui.id().with("camera_view"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if !self.show_settings
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let offset = (pointer - rect.center()) * (2.0 / rect.height());
            if let Some(index) = Renderer::new(&self.scene, true)
                .with_distance(self.render_distance)
                .pick_object([offset.x, -offset.y], self.mode == ViewMode::Wireframe)
            {
                self.object = Some(index);
                self.palette = Palette::Objects;
            }
        }
        if !self.show_settings && response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let delta = ui.input(|input| input.pointer.delta());
            let camera = &mut self.scene.camera;
            camera.yaw = (camera.yaw + delta.x * 0.24 + 180.0).rem_euclid(360.0) - 180.0;
            camera.pitch = (camera.pitch - delta.y * 0.24).clamp(-88.0, 88.0);
        }
        if !self.show_settings && response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            self.scene.camera.fov = (self.scene.camera.fov - scroll * 0.09).clamp(15.0, 100.0);
        }
        if !self.show_settings && response.hovered() && !ui.ctx().wants_keyboard_input() {
            let (horizontal, vertical, orbit, dt) = ui.input(|input| {
                let axis = |positive, negative| {
                    i32::from(input.key_down(positive)) as f32
                        - i32::from(input.key_down(negative)) as f32
                };
                (
                    axis(Key::D, Key::A),
                    axis(Key::W, Key::S),
                    input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift,
                    input.stable_dt.min(0.1),
                )
            });
            if horizontal != 0.0 || vertical != 0.0 {
                self.camera_navigation = orbit;
                if orbit {
                    let pivot = self
                        .object
                        .and_then(|index| self.scene.objects.get(index))
                        .map_or([0.0, 0.0, 0.0], |object| object.position);
                    orbit_camera(&mut self.scene.camera, pivot, horizontal, vertical, dt);
                } else if ui.input(|input| input.modifiers == egui::Modifiers::NONE) {
                    let camera = &mut self.scene.camera;
                    let (sy, cy) = camera.yaw.to_radians().sin_cos();
                    let (sp, cp) = camera.pitch.to_radians().sin_cos();
                    let speed = 8.0 * dt;
                    camera.x = (camera.x + (sy * cp * vertical + cy * horizontal) * speed)
                        .clamp(-100.0, 100.0);
                    camera.y = (camera.y + sp * vertical * speed).clamp(-100.0, 100.0);
                    camera.z = (camera.z + (cy * cp * vertical - sy * horizontal) * speed)
                        .clamp(-100.0, 100.0);
                }
                ui.ctx().request_repaint();
            }
        }
        if self.mode == ViewMode::Wireframe {
            self.wireframe(ui, rect);
        } else {
            paint_image(ui, rect, &self.preview);
        }
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0_f32, LINE),
            egui::StrokeKind::Inside,
        );
    }

    fn sculpt_view(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui
            .interact(rect, ui.id().with("height_sculpt"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Crosshair);
        let cursor = response
            .interact_pointer_pos()
            .filter(|pos| rect.contains(*pos));
        let pointer_down = response.is_pointer_button_down_on();
        if !self.show_settings
            && (pointer_down || response.clicked())
            && let Some(cursor) = cursor
        {
            let world = pos2(
                X_MIN + (cursor.x - rect.left()) / rect.width() * GRID_SPAN,
                Z_MIN + (rect.bottom() - cursor.y) / rect.height() * GRID_SPAN,
            );
            let reversed = self.lower ^ ui.input(|input| input.modifiers.shift);
            let strength = self.brush_strength * if reversed { -1.0 } else { 1.0 };
            if let Some(previous) = self.last_brush {
                let travel = previous.distance(world);
                if travel > 0.05 {
                    let stamps = (travel / (self.brush_radius * 0.34)).ceil() as usize;
                    for index in 1..=stamps {
                        let stamp = previous.lerp(world, index as f32 / stamps as f32);
                        self.scene
                            .terrain
                            .brush(stamp.x, stamp.y, self.brush_radius, strength);
                    }
                }
            } else {
                self.scene
                    .terrain
                    .brush(world.x, world.y, self.brush_radius, strength);
            }
            self.last_brush = pointer_down.then_some(world);
            self.heightmap_dirty = true;
        } else {
            self.last_brush = None;
        }
        if self.heightmap_dirty {
            let mut pixels = Vec::with_capacity(GRID_SIZE * GRID_SIZE);
            for row in (0..GRID_SIZE).rev() {
                for column in 0..GRID_SIZE {
                    let height = self
                        .scene
                        .terrain
                        .height_at(X_MIN + column as f32, Z_MIN + row as f32);
                    let value = ((height + 5.0) * 11.0 + 29.0).clamp(0.0, 255.0) as u8;
                    pixels.push(
                        if self.scene.water.visible && height < self.scene.water.level {
                            Color32::from_rgb(
                                value / 2,
                                value.saturating_add(12),
                                value.saturating_add(20),
                            )
                        } else {
                            Color32::from_gray(value)
                        },
                    );
                }
            }
            let image = egui::ColorImage::new([GRID_SIZE, GRID_SIZE], pixels);
            if let Some(texture) = &mut self.heightmap {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.heightmap = Some(ui.ctx().load_texture(
                    "terrain heightmap",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
            self.heightmap_dirty = false;
        }
        if let Some(texture) = &self.heightmap {
            paint_image(ui, rect, texture);
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        for index in 1..8 {
            let step = index as f32 / 8.0;
            let x = rect.left() + rect.width() * step;
            let y = rect.top() + rect.height() * step;
            let stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(22));
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
            painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
        }
        if let Some(cursor) = response.hover_pos().or(cursor) {
            let radius = self.brush_radius / GRID_SPAN * rect.width();
            painter.circle_stroke(cursor, radius, Stroke::new(1.5_f32, GREEN));
        }
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0_f32, LINE),
            egui::StrokeKind::Inside,
        );
    }

    fn wireframe(&self, ui: &Ui, rect: Rect) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, Color32::from_rgb(36, 44, 39));
        let camera = View::new(self.scene.camera);
        let draw = |a, b, color| {
            if let Some(projected) = camera.project_line(a, b) {
                let pixels =
                    projected.map(|[x, y]| rect.center() + vec2(x, -y) * rect.height() * 0.5);
                painter.line_segment(pixels, Stroke::new(1.0_f32, color));
            }
        };
        let terrain = &self.scene.terrain;
        if terrain.visible {
            let ground = |x, z| Vec3(x, terrain.height_at(x, z), z);
            for row in 0..=32 {
                for column in 0..=32 {
                    let x = X_MIN + column as f32 * 2.0;
                    let z = Z_MIN + row as f32 * 2.0;
                    let start = ground(x, z);
                    let color = if self.scene.water.visible && start.1 < self.scene.water.level {
                        Color32::from_rgb(70, 96, 77)
                    } else {
                        TERRAIN_LINES
                    };
                    if column < 32 {
                        draw(start, ground(x + 2.0, z), color);
                    }
                    if row < 32 {
                        draw(start, ground(x, z + 2.0), color);
                    }
                }
            }
        }
        if self.scene.water.visible {
            let y = self.scene.water.level;
            draw(Vec3(-32.0, y, -12.0), Vec3(-32.0, y, 52.0), WATER_LINES);
            draw(Vec3(-32.0, y, 52.0), Vec3(32.0, y, 52.0), WATER_LINES);
            draw(Vec3(32.0, y, 52.0), Vec3(32.0, y, -12.0), WATER_LINES);
            draw(Vec3(32.0, y, -12.0), Vec3(-32.0, y, -12.0), WATER_LINES);
        }
        for (index, object) in self
            .scene
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| object.visible)
        {
            let tint = if self.palette == Palette::Objects && self.object == Some(index) {
                Color32::from_rgb(238, 196, 114)
            } else {
                GREEN
            };
            object_lines(object, |a, b| draw(a, b, tint));
        }
    }
}

pub(super) fn object_lines(object: &Object, draw: impl Fn(Vec3, Vec3)) {
    let transform = ObjectTransform::new(object);
    let point = |coordinate| transform.position(coordinate);
    match object.shape {
        Shape::Terrain => {
            if let Some(recipe) = &object.terrain {
                let field = recipe.cached_heightfield();
                let segments = 32;
                let vertex = |x: usize, z: usize| {
                    let x = -1.0 + 2.0 * x as f32 / segments as f32;
                    let z = -1.0 + 2.0 * z as f32 / segments as f32;
                    point([x, field.sample(x, z), z])
                };
                for z in 0..=segments {
                    for x in 0..=segments {
                        if x < segments {
                            draw(vertex(x, z), vertex(x + 1, z));
                        }
                        if z < segments {
                            draw(vertex(x, z), vertex(x, z + 1));
                        }
                    }
                }
            }
        }
        Shape::Box | Shape::RectangularPrism => {
            for i in 0..8 {
                let corner = |index: usize| {
                    std::array::from_fn(|axis| if index & (1 << axis) == 0 { -1.0 } else { 1.0 })
                };
                for axis in 0..3 {
                    if i & (1 << axis) == 0 {
                        draw(point(corner(i)), point(corner(i | (1 << axis))));
                    }
                }
            }
        }
        Shape::Sphere => {
            for axis in 0..3 {
                let circle = |index: usize| {
                    let (sine, cosine) = (index as f32 * std::f32::consts::TAU / 24.0).sin_cos();
                    let mut coordinate = [0.0; 3];
                    coordinate[axis] = sine;
                    coordinate[(axis + 1) % 3] = cosine;
                    point(coordinate)
                };
                for i in 0..24 {
                    draw(circle(i), circle(i + 1));
                }
            }
        }
        Shape::Torus => {
            if object.torus_square_profile {
                // Four concentric edges and radial uprights outline the hollow well.
                let step = std::f32::consts::TAU / 32.0;
                let ring = |angle: f32, radius: f32, y: f32| {
                    point([radius * angle.cos(), y, radius * angle.sin()])
                };
                for i in 0..32 {
                    let angle = i as f32 * step;
                    for y in [-0.3, 0.3] {
                        for radius in [0.4, 1.0] {
                            draw(ring(angle, radius, y), ring(angle + step, radius, y));
                        }
                        if i % 4 == 0 {
                            draw(ring(angle, 0.4, y), ring(angle, 1.0, y));
                        }
                    }
                    if i % 4 == 0 {
                        for radius in [0.4, 1.0] {
                            draw(ring(angle, radius, -0.3), ring(angle, radius, 0.3));
                        }
                    }
                }
                return;
            }
            // Major radius .7 and tube radius .3 match the renderer's field.
            let ring = |u: f32, v: f32| {
                point([
                    (0.7 + 0.3 * v.cos()) * u.cos(),
                    0.3 * v.sin(),
                    (0.7 + 0.3 * v.cos()) * u.sin(),
                ])
            };
            let step = std::f32::consts::TAU / 32.0;
            for i in 0..32 {
                for j in 0..8 {
                    let u = i as f32 * step;
                    let v = j as f32 * std::f32::consts::TAU / 8.0;
                    draw(ring(u, v), ring(u + step, v));
                    if i % 4 == 0 {
                        draw(ring(u, v), ring(u, v + std::f32::consts::TAU / 8.0));
                    }
                }
            }
        }
        Shape::Bean => {
            for (cx, cy, radius) in [(-0.35, 0.15, 0.68), (0.3, -0.2, 0.78)] {
                for axis in 0..3 {
                    let circle = |i: usize| {
                        let (sine, cosine) = (i as f32 * std::f32::consts::TAU / 24.0).sin_cos();
                        let mut p = [cx, cy, 0.0];
                        p[axis] += radius * sine;
                        p[(axis + 1) % 3] += radius * cosine;
                        point(p)
                    };
                    for i in 0..24 {
                        draw(circle(i), circle(i + 1));
                    }
                }
            }
        }
        shape => {
            let sides = match shape {
                Shape::Pyramid => 4,
                Shape::Decagon => 10,
                Shape::Cusgon => object.cusgon_sides.clamp(3, 32) as usize,
                _ => 24,
            };
            let half_height = match shape {
                Shape::Disc => 0.12,
                Shape::Decagon | Shape::Cusgon => 0.16,
                _ => 1.0,
            };
            let top_radius = if matches!(shape, Shape::Cone | Shape::Pyramid) {
                0.0
            } else {
                1.0
            };
            let vertex = |i: usize, y: f32, radius: f32| {
                let angle = std::f32::consts::TAU * i as f32 / sides as f32
                    + if shape == Shape::Pyramid {
                        std::f32::consts::FRAC_PI_4
                    } else {
                        0.0
                    };
                let radius = if shape == Shape::Pyramid {
                    radius * std::f32::consts::SQRT_2
                } else {
                    radius
                };
                point([radius * angle.cos(), y, radius * angle.sin()])
            };
            for i in 0..sides {
                draw(
                    vertex(i, -half_height, 1.0),
                    vertex(i + 1, -half_height, 1.0),
                );
                draw(
                    vertex(i, half_height, top_radius),
                    vertex(i + 1, half_height, top_radius),
                );
                if sides <= 10 || i % 4 == 0 {
                    draw(
                        vertex(i, -half_height, 1.0),
                        vertex(i, half_height, top_radius),
                    );
                }
            }
        }
    }
}

fn fit(bounds: Rect, size: Vec2) -> Rect {
    let scale = (bounds.width() / size.x)
        .min(bounds.height() / size.y)
        .max(0.0);
    Rect::from_center_size(bounds.center(), size * scale)
}

fn paint_image(ui: &Ui, rect: Rect, texture: &TextureHandle) {
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
}

pub(super) fn draw_texture(ui: &Ui, bounds: Rect, texture: &TextureHandle) {
    paint_image(ui, fit(bounds, texture.size_vec2()), texture);
}

#[cfg(test)]
#[path = "../../Testing/unit/viewport.rs"]
mod tests;

// Orbit the selected object, or the scene origin if no object is selected.
fn orbit_camera(
    camera: &mut crate::scene::Camera,
    pivot: [f32; 3],
    horizontal: f32,
    vertical: f32,
    dt: f32,
) {
    let dx = camera.x - pivot[0];
    let dy = camera.y - pivot[1];
    let dz = camera.z - pivot[2];
    let radius = (dx * dx + dy * dy + dz * dz).sqrt().max(0.1);
    let azimuth = dx.atan2(dz) + horizontal * dt;
    let elevation = (dy / radius).clamp(-1.0, 1.0).asin();
    let elevation = (elevation + vertical * dt).clamp(-1.52, 1.52);
    let (se, ce) = elevation.sin_cos();
    let (sa, ca) = azimuth.sin_cos();
    let position = [
        pivot[0] + radius * ce * sa,
        pivot[1] + radius * se,
        pivot[2] + radius * ce * ca,
    ];
    // Keep saved camera coordinates within the scene file's supported range.
    if position.iter().all(|v| (-100.0..=100.0).contains(v)) {
        camera.x = position[0];
        camera.y = position[1];
        camera.z = position[2];
        camera.yaw = ((-sa).atan2(-ca).to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        camera.pitch = (-elevation.to_degrees()).clamp(-88.0, 88.0);
    }
}

#[cfg(test)]
#[path = "../../Testing/unit/viewport_navigation_tests.rs"]
mod navigation_tests;
