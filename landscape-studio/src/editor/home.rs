//! Startup screen, application appearance settings and scene-template selection.
//!
//! Discovers scene files on opening and loads them as unsaved documents. Existing
//! preview images are decoded once per opening; missing images are rendered on a
//! background thread when selected, and cached beside the scene when possible.
use super::{DARK, Editor, INK, PANEL, PAPER};
use crate::scene::Scene;
use eframe::egui::{self, Color32, Context, RichText, Stroke, TextureOptions, Vec2};

pub(super) use crate::app_settings::AppTheme;

impl Editor {
    pub(super) fn home(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(RichText::new("◈  TERRACRY").size(30.0).strong().color(DARK));
                    if self.app_mode.is_admin() {
                        ui.label(RichText::new("ADMIN MODE").strong().color(DARK));
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Your next landscape starts here")
                            .size(15.0)
                            .color(INK),
                    );
                    ui.add_space(35.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(((ui.available_width() - 3.0 * 220.0 - 20.0) / 2.0).max(0.0));
                        for (icon, title, description, choice) in [
                            ("+", "Create New Scene", "Create a new scene", 0),
                            ("▣", "Open Existing Scene", "Open an already made scene", 1),
                            (
                                "◇",
                                "Template Scenes",
                                "Use a template scene to get started",
                                2,
                            ),
                        ] {
                            if home_card(ui, icon, title, description).clicked() {
                                match choice {
                                    0 => {
                                        self.replace_document(Scene::blank(), None);
                                        self.show_home = false;
                                    }
                                    1 => {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_title("Open Landscape")
                                            .add_filter("TerraCry Scene", &["terra", "json"])
                                            .pick_file()
                                        {
                                            match Scene::open(&path) {
                                                Ok(scene) => {
                                                    self.replace_document(scene, Some(path));
                                                    self.show_home = false;
                                                }
                                                Err(error) => {
                                                    self.message = format!("Open failed — {error}")
                                                }
                                            }
                                        }
                                    }
                                    _ => self.show_templates = true,
                                }
                            }
                        }
                    });
                    ui.add_space(28.0);
                    if super::settings_icon::button(ui).clicked() {
                        self.show_settings = true;
                    }
                    if !self.message.is_empty() {
                        ui.add_space(12.0);
                        ui.label(&self.message);
                    }
                });
            });
        self.template_window(ctx);
        self.settings_window(ctx);
    }

    /// Keep the scrollable catalog separate from the selected scene's preview.
    /// Browsing only changes selection; loading is an explicit document action.
    fn template_window(&mut self, ctx: &Context) {
        if self.show_templates {
            if !self.templates_loaded {
                match crate::scene_templates::discover() {
                    Ok(templates) => {
                        self.templates = templates;
                        self.templates_loaded = true;
                        self.selected_template = 0;
                        self.load_template_previews(ctx);
                    }
                    Err(error) => {
                        self.message = format!("Template discovery failed — {error}");
                        self.show_templates = false;
                        return;
                    }
                }
            }
            self.update_template_preview(ctx);
            let width = (ctx.screen_rect().width() - 64.0).clamp(420.0, 760.0);
            let body_height = (ctx.screen_rect().height() - 180.0).clamp(240.0, 520.0);
            let list_width = width * 0.27;
            let mut load_selected = false;
            let mut open = true;
            egui::Window::new("Template Scenes")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(width, body_height + 48.0))
                .show(ctx, |ui| {
                    ui.label("Select a scene to preview it, then load it when you're ready.");
                    ui.add_space(8.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(list_width, body_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("template-list")
                                    .max_height(body_height)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for (id, template) in self.templates.iter().enumerate() {
                                            let button = egui::Button::new(&template.name)
                                                .selected(self.selected_template == id);
                                            if ui
                                                .add_sized([ui.available_width(), 44.0], button)
                                                .clicked()
                                            {
                                                self.selected_template = id;
                                            }
                                        }
                                    });
                            },
                        );
                        ui.separator();
                        ui.vertical(|ui| {
                            let id = self.selected_template;
                            let Some(template) = self.templates.get(id) else {
                                ui.label("No template scenes found in the landscape folder.");
                                return;
                            };
                            ui.heading(&template.name);
                            ui.label(&template.description);
                            ui.add_space(10.0);
                            // Fit 4:3 renders without cropping, leaving room for the action.
                            let image_width =
                                ui.available_width().min((body_height - 144.0) * 4.0 / 3.0);
                            let size = Vec2::new(image_width, image_width * 0.75);
                            if let Some(texture) = &self.template_previews[id] {
                                ui.add(egui::Image::new((texture.id(), size)).corner_radius(6));
                            } else {
                                ui.allocate_ui(size, |ui| {
                                    ui.centered_and_justified(|ui| {
                                        ui.label(if self.template_preview_job.is_some() {
                                            "Generating preview…"
                                        } else {
                                            "Preview unavailable"
                                        })
                                    });
                                });
                            }
                            ui.add_space(12.0);
                            load_selected = ui
                                .add_sized([140.0, 32.0], egui::Button::new("Load scene"))
                                .clicked();
                            ui.small("Your edits will be saved as a new scene.");
                        });
                    });
                });
            self.show_templates &= open;
            if load_selected {
                match Scene::open(&self.templates[self.selected_template].path) {
                    Ok(scene) => {
                        self.replace_document(scene, None);
                        self.show_home = false;
                    }
                    Err(error) => self.message = format!("Template load failed — {error}"),
                }
                self.show_templates = false;
            }
        }
        if !self.show_templates {
            // Reload on the next visit to pick up hand-edited template previews.
            self.template_previews.clear();
            self.template_preview_attempted.clear();
            self.templates.clear();
            self.templates_loaded = false;
        }
    }

    /// Decode bundled renders without starting ray tracing on the UI thread.
    fn load_template_previews(&mut self, ctx: &Context) {
        self.template_previews = self
            .templates
            .iter()
            .enumerate()
            .map(|(id, template)| {
                let path = template.path.with_extension("png");
                let rgb = image::open(path).ok()?.to_rgb8();
                let size = [rgb.width() as usize, rgb.height() as usize];
                Some(ctx.load_texture(
                    format!("template-{id}"),
                    egui::ColorImage::from_rgb(size, rgb.as_raw()),
                    TextureOptions::LINEAR,
                ))
            })
            .collect();
        self.template_preview_attempted = vec![false; self.templates.len()];
    }

    /// Render one missing thumbnail at a time without blocking interaction.
    fn update_template_preview(&mut self, ctx: &Context) {
        if let Some(job) = &self.template_preview_job {
            match job.try_recv() {
                Ok((path, image)) => {
                    if let Some(id) = self
                        .templates
                        .iter()
                        .position(|template| template.path == path)
                    {
                        if let Some(image) = image {
                            self.template_previews[id] = Some(ctx.load_texture(
                                format!("template-generated-{id}"),
                                image,
                                TextureOptions::LINEAR,
                            ));
                        }
                    }
                    self.template_preview_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.template_preview_job = None
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let id = self.selected_template;
        if self.template_preview_job.is_some()
            || id >= self.templates.len()
            || self.template_previews[id].is_some()
            || self.template_preview_attempted[id]
        {
            return;
        }
        self.template_preview_attempted[id] = true;
        let path = self.templates[id].path.clone();
        let repaint = ctx.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.template_preview_job = Some(receiver);
        std::thread::spawn(move || {
            let image = Scene::open(&path).ok().map(|scene| {
                let (width, height) = (320, 240);
                let pixels = crate::landscape::Renderer::new(&scene, true).rgb(width, height);
                // A read-only installation can still display the in-memory image.
                let _ = image::save_buffer(
                    path.with_extension("png"),
                    &pixels,
                    width,
                    height,
                    image::ColorType::Rgb8,
                );
                egui::ColorImage::from_rgb([width as usize, height as usize], &pixels)
            });
            let _ = sender.send((path, image));
            repaint.request_repaint();
        });
    }
}

/// Draw a large single clickable card with a simple geometric icon.
fn home_card(ui: &mut egui::Ui, icon: &str, title: &str, description: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(220.0), egui::Sense::click());
    let painter = ui.painter();
    let fill = if response.hovered() {
        Color32::from_rgb(230, 235, 217)
    } else {
        PAPER
    };
    painter.rect_filled(rect, 12.0, fill);
    painter.rect_stroke(
        rect,
        12.0,
        Stroke::new(1.0_f32, Color32::from_rgb(117, 123, 112)),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(rect.center_top() + egui::vec2(0.0, 62.0), 33.0, DARK);
    painter.text(
        rect.center_top() + egui::vec2(0.0, 62.0),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(35.0),
        ui.visuals().selection.bg_fill,
    );
    painter.text(
        rect.center_top() + egui::vec2(0.0, 128.0),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(17.0),
        INK,
    );
    let subtitle = if description.len() > 30 {
        "Use a template scene\nto get started"
    } else {
        description
    };
    painter.text(
        rect.center_top() + egui::vec2(0.0, 164.0),
        egui::Align2::CENTER_CENTER,
        subtitle,
        egui::FontId::proportional(13.0),
        INK,
    );
    response
}
