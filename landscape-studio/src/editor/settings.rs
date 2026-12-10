//! Modal application settings with a category sidebar and spacious control rows.
//!
//! Uses the editor palette while borrowing the reference's centered title, large
//! category buttons and bottom restore action. Changes affect subsequent render
//! jobs immediately; restoring defaults rereads the editable JSON on disk.
use super::{Editor, PANEL, home::AppTheme};
use crate::app_settings::{AppSettings, MAX_DISTANCE, MIN_DISTANCE};
use eframe::egui::{self, Context, RichText};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Performance,
    Appearance,
    Admin,
}

impl Editor {
    pub(super) fn settings_window(&mut self, ctx: &Context) {
        if !self.show_settings {
            return;
        }
        let old_distance = self.render_distance;
        let old_theme = self.app_theme;
        let mut close = false;
        let size = ctx.screen_rect().size();
        let width = (size.x - 64.0).clamp(320.0, 900.0);
        let height = (size.y - 100.0).clamp(240.0, 580.0);
        let response = egui::Modal::new(egui::Id::new("application_settings"))
            .frame(egui::Frame::window(&ctx.style()).fill(PANEL).corner_radius(12).inner_margin(24))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    close = ui.button(RichText::new("×").size(24.0)).on_hover_text("Close settings").clicked();
                    ui.allocate_ui_with_layout(
                        egui::vec2((width - 72.0).max(0.0), 36.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| { ui.heading("Settings"); },
                    );
                });
                ui.add_space(24.0);
                egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let sidebar = (width * 0.29).clamp(150.0, 240.0);
                        ui.allocate_ui_with_layout(egui::vec2(sidebar, height - 90.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.settings_search).hint_text("Search settings…").desired_width(sidebar));
                            ui.add_space(12.0);
                            for (category, label) in [(Category::Performance, "◷  Performance"), (Category::Appearance, "◈  Appearance"), (Category::Admin, "Admin")] {
                                if category == Category::Admin && !self.app_mode.is_admin() {
                                    continue;
                                }
                                if ui.add_sized([sidebar, 58.0], egui::Button::new(RichText::new(label).size(18.0)).selected(self.settings_category == category).corner_radius(8)).clicked() {
                                    self.settings_category = category;
                                    self.settings_search.clear();
                                }
                                ui.add_space(8.0);
                            }
                            ui.add_space((height - 320.0).max(20.0));
                            if ui.add_sized([sidebar, 42.0], egui::Button::new("Restore defaults").corner_radius(6)).clicked() {
                                match AppSettings::load() {
                                    Ok(defaults) => {
                                        self.render_distance = defaults.render_distance;
                                        self.app_theme = defaults.theme;
                                        self.settings_error.clear();
                                    }
                                    Err(error) => self.settings_error = error,
                                }
                            }
                        });
                        ui.add_space(24.0);
                        ui.vertical(|ui| {
                            ui.set_width((width - sidebar - 36.0).max(140.0));
                            let query = self.settings_search.trim().to_lowercase();
                            let performance = if query.is_empty() { self.settings_category == Category::Performance } else { "performance maximum render distance".contains(&query) };
                            let appearance = if query.is_empty() { self.settings_category == Category::Appearance } else { "appearance editor theme accent color".contains(&query) };
                            let admin = self.app_mode.is_admin() && if query.is_empty() { self.settings_category == Category::Admin } else { "admin diagnostics".contains(&query) };
                            if admin {
                                ui.heading("Admin diagnostics");
                                ui.label("Application admin mode is active for this session.");
                                ui.label(format!("TerraCry {}", env!("CARGO_PKG_VERSION")));
                                ui.label(format!("Scene objects: {}", self.scene.objects.len()));
                                ui.label(format!("Preview running: {}", self.preview_job.is_some()));
                                ui.label(format!("Export running: {}", self.export_job.is_some()));
                                ui.label("Settings defaults path:");
                                ui.monospace(AppSettings::defaults_path().display().to_string());
                            }
                            if performance {
                                ui.heading("Performance");
                                ui.add_space(20.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Maximum render distance").size(17.0));
                                    ui.add(egui::DragValue::new(&mut self.render_distance).range(MIN_DISTANCE..=MAX_DISTANCE).speed(1.0).suffix(" units"));
                                });
                                ui.add_space(12.0);
                                ui.label("Controls geometry visibility, selection and new exports. Greater distances can take longer to render.");
                                ui.small("Water continues to the horizon.");
                            }
                            if appearance {
                                ui.add_space(12.0);
                                ui.heading("Appearance");
                                ui.add_space(20.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Editor theme").size(17.0));
                                    egui::ComboBox::from_id_salt("settings_theme").selected_text(match self.app_theme { AppTheme::Green => "Bryce Green", AppTheme::Blue => "Slate Blue", AppTheme::Amber => "Warm Amber" }).show_ui(ui, |ui| {
                                        for (theme, name) in [(AppTheme::Green, "Bryce Green"), (AppTheme::Blue, "Slate Blue"), (AppTheme::Amber, "Warm Amber")] {
                                            ui.selectable_value(&mut self.app_theme, theme, name);
                                        }
                                    });
                                });
                            }
                            if !performance && !appearance && !admin { ui.label("No matching settings."); }
                            ui.add_space(30.0);
                            ui.small("Changes apply immediately for this session.");
                            ui.small("Edit settings.defaults.json to change startup defaults; Restore defaults reloads it.").on_hover_text(AppSettings::defaults_path().display().to_string());
                            if !self.settings_error.is_empty() {
                                ui.add_space(12.0);
                                ui.colored_label(ui.visuals().error_fg_color, &self.settings_error);
                            }
                        });
                    });
                });
            });
        if old_distance != self.render_distance {
            self.preview_dirty = true;
        }
        if old_theme != self.app_theme {
            super::theme::apply_theme(ctx, self.app_theme);
        }
        if close || response.should_close() {
            self.show_settings = false;
        }
    }
}
