//! Startup screen, application appearance settings and scene-template selection.
//!
//! The scene_templates module owns the catalog and scene builders. Templates open
//! as unsaved documents. References and limits are in research/scene-templates.md.
use super::{DARK, Editor, INK, PANEL, PAPER};
use crate::scene::Scene;
use eframe::egui::{self, Color32, Context, RichText, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AppTheme {
    #[default]
    Green,
    Blue,
    Amber,
}

impl Editor {
    pub(super) fn home(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(RichText::new("◈  TERRACRY").size(30.0).strong().color(DARK));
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
                    if ui.button("Settings…").clicked() {
                        self.show_settings = true;
                    }
                    if !self.message.is_empty() {
                        ui.add_space(12.0);
                        ui.label(&self.message);
                    }
                });
            });
        if self.show_templates {
            let mut open = true;
            egui::Window::new("Template Scenes")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Choose a starting point. Your edits will be saved as a new scene.");
                    ui.add_space(8.0);
                    for (id, &(name, description, _)) in
                        crate::scene_templates::TEMPLATES.iter().enumerate()
                    {
                        if ui.button(name).clicked() {
                            match crate::scene_templates::build(id) {
                                Ok(scene) => {
                                    self.replace_document(scene, None);
                                    self.show_home = false;
                                    self.show_templates = false;
                                }
                                Err(error) => {
                                    self.message = format!("Template load failed — {error}");
                                    self.show_templates = false;
                                }
                            }
                        }
                        ui.small(description);
                        ui.add_space(5.0);
                    }
                });
            self.show_templates &= open;
        }
        self.settings_window(ctx);
    }

    pub(super) fn settings_window(&mut self, ctx: &Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("APPLICATION THEME").strong());
                ui.label("Choose the editor's accent color.");
                for (theme, name) in [
                    (AppTheme::Green, "Bryce Green"),
                    (AppTheme::Blue, "Slate Blue"),
                    (AppTheme::Amber, "Warm Amber"),
                ] {
                    if ui
                        .selectable_value(&mut self.app_theme, theme, name)
                        .changed()
                    {
                        super::theme::apply_theme(ctx, theme);
                    }
                }
                ui.small("Theme applies for this session.");
            });
        self.show_settings = open;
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
