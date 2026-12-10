//! Terrain Lab creation and selected-landform controls.
//!
//! Generated landforms are ordinary scene objects, so selection, transforms,
//! duplication, undo/redo and embedded materials use the existing editor paths.
//! Creation never replaces ground geometry. An island group can enable water;
//! the complete scene edit is captured by the normal undo mechanism.
use super::{Editor, Palette, ViewMode, section};
use crate::scene::{Landform, MAX_ITEMS, Object, TerrainRecipe, TerrainSize};
use eframe::egui::{self, Ui};

#[derive(Default)]
pub(super) struct GeneratorState {
    pub recipe: TerrainRecipe,
    pub size: TerrainSize,
}

impl Editor {
    pub(super) fn terrain_generator_ui(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new("GENERATE LANDFORM")
            .default_open(true)
            .show(ui, |ui| {
                recipe_controls(ui, &mut self.terrain_generator.recipe);
                egui::ComboBox::from_id_salt("new_terrain_size")
                    .selected_text(self.terrain_generator.size.label())
                    .show_ui(ui, |ui| {
                        for size in TerrainSize::ALL {
                            ui.selectable_value(
                                &mut self.terrain_generator.size,
                                size,
                                size.label(),
                            );
                        }
                    });
                ui.small("Creates a separate object. Island groups enable water if it is hidden.");
                if ui
                    .add_enabled(
                        self.scene.objects.len() < MAX_ITEMS,
                        egui::Button::new("Generate landform"),
                    )
                    .clicked()
                {
                    self.create_landform();
                }
            });
        ui.add_space(8.0);
    }

    pub(super) fn create_landform(&mut self) {
        if self.scene.objects.len() >= MAX_ITEMS {
            return;
        }
        let recipe = &self.terrain_generator.recipe;
        let scale = self.terrain_generator.size.scale(recipe.kind);
        let camera = self.scene.camera;
        let (sin, cos) = camera.yaw.to_radians().sin_cos();
        let distance = 12.0 + scale[0];
        let x = (camera.x + sin * distance).clamp(-100.0, 100.0);
        let z = (camera.z + cos * distance).clamp(-100.0, 100.0);
        let ground = if self.scene.terrain.visible {
            self.scene.terrain.height_at(x, z)
        } else {
            0.0
        };
        let y = if recipe.kind == Landform::Islands {
            if !self.scene.water.visible {
                self.scene.water.visible = true;
                self.scene.water.level = (ground + scale[1] * 0.18).clamp(-15.0, 15.0);
            }
            self.scene.water.level - scale[1] * 0.18
        } else {
            ground
        };
        let object = recipe.object(self.terrain_generator.size, [x, y.clamp(-100.0, 100.0), z]);
        self.scene.objects.push(object);
        self.object = Some(self.scene.objects.len() - 1);
        self.palette = Palette::Objects;
        self.mode = ViewMode::Rendered;
        self.message =
            "Landform created. Attach .mat files or image maps in the object inspector.".into();
    }
}

/// Recipe edits preserve transforms and attached materials; size buttons are explicit.
pub(super) fn object_controls(ui: &mut Ui, object: &mut Object) {
    let Some(recipe) = &mut object.terrain else {
        return;
    };
    egui::CollapsingHeader::new("LANDFORM GENERATOR").default_open(true).show(ui, |ui| {
        recipe_controls(ui,recipe);
        ui.horizontal_wrapped(|ui| {
            ui.label("Resize:");
            for size in TerrainSize::ALL {
                if ui.small_button(size.label()).clicked() { object.scale = size.scale(recipe.kind); }
            }
        });
        ui.checkbox(&mut recipe.layer_colors,"Altitude / slope colors");
        if recipe.layer_colors {
            super::palette::color(ui,"Cliff rock",&mut recipe.rock_color);
            super::palette::color(ui,"Shore sand",&mut recipe.shore_color);
            if recipe.kind == Landform::Mountain {
                super::palette::color(ui,"Summit snow",&mut recipe.snow_color);
                ui.add(egui::Slider::new(&mut recipe.snowline,0.2..=1.0).text("Snow line"));
            }
        }
        ui.small("Image color maps override layer colors. Load .mat or use the material and image tabs below. Height maps add bump relief.");
    });
    section(ui, "LANDFORM MATERIAL & TRANSFORM");
}

fn recipe_controls(ui: &mut Ui, recipe: &mut TerrainRecipe) {
    egui::ComboBox::from_id_salt("landform_kind")
        .selected_text(recipe.kind.label())
        .show_ui(ui, |ui| {
            for kind in Landform::ALL {
                ui.selectable_value(&mut recipe.kind, kind, kind.label());
            }
        });
    ui.horizontal(|ui| {
        ui.label("Seed");
        ui.add(egui::DragValue::new(&mut recipe.seed));
        if ui.button("New variation").clicked() {
            recipe.seed = recipe.seed.wrapping_add(1);
        }
    });
    ui.add(egui::Slider::new(&mut recipe.roughness, 0.0..=1.0).text("Ruggedness"));
    ui.add(egui::Slider::new(&mut recipe.erosion, 0..=12).text("Thermal erosion"));
}

#[cfg(test)]
#[path = "../../Testing/unit/generated_terrain_editor.rs"]
mod tests;
