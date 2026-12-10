//! Local-light controls in the Sky & Fog palette.
//!
//! Lights are scene data, so normal document saving, undo/redo and preview
//! invalidation apply. A bounded list keeps CPU shadow-ray costs predictable.
use super::{Editor, section};
use crate::scene::{MAX_LIGHTS, PointLight};
use eframe::egui::{self, Ui};

impl Editor {
    pub(super) fn lights_palette(&mut self, ui: &mut Ui) {
        ui.add_space(12.0);
        section(ui, "RADIAL LIGHTS");
        ui.small("Colored point lights with distance falloff.");
        if ui
            .add_enabled(
                self.scene.lights.len() < MAX_LIGHTS,
                egui::Button::new("Add light"),
            )
            .clicked()
        {
            // Start over the selected object, or over the scene origin.
            let mut light = PointLight::default();
            if let Some(object) = self.object.and_then(|index| self.scene.objects.get(index)) {
                light.position = object.position;
                light.position[1] = (light.position[1] + object.scale[1] + 4.0).min(100.0);
            }
            self.scene.lights.push(light);
        }
        let mut remove = None;
        for (index, light) in self.scene.lights.iter_mut().enumerate() {
            ui.push_id(("radial_light", index), |ui| {
                egui::CollapsingHeader::new(format!("Light {}", index + 1))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut light.enabled, "Enabled");
                            if ui.button("Remove").clicked() { remove = Some(index); }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Color");
                            ui.color_edit_button_rgb(&mut light.color);
                        });
                        for (label, value) in ["X", "Y", "Z"].into_iter().zip(&mut light.position) {
                            ui.horizontal(|ui| {
                                ui.label(label);
                                ui.add(egui::DragValue::new(value).speed(0.05).range(-100.0..=100.0));
                            });
                        }
                        ui.add(egui::Slider::new(&mut light.intensity, 0.0..=1000.0).logarithmic(true).text("Intensity"));
                        ui.add(egui::Slider::new(&mut light.falloff_radius, 0.1..=10.0).text("Falloff floor"))
                            .on_hover_text("Minimum attenuation distance. Limits brightness near the source; shadows stay sharp.");
                        ui.checkbox(&mut light.casts_shadows, "Cast shadows");
                    });
            });
        }
        if let Some(index) = remove {
            self.scene.lights.remove(index);
        }
        ui.small("Lower material ambience for stronger light-and-shadow contrast.");
    }
}
