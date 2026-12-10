//! Editor palettes for scene properties, materials and render output settings.
use super::{Editor, PANEL, Palette, ViewMode, panel_frame, section};
use crate::scene::{
    Antialiasing, Camera, Hill, MAX_IMAGE_SIZE, MAX_ITEMS, MIN_IMAGE_SIZE, Object, Shape,
    TexturePattern,
};
use eframe::egui::{self, Context, Ui};
use std::ops::RangeInclusive;

/// Selected inspector section; basic object controls remain visible above it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ObjectSection {
    Transform,
    Procedural,
    Image,
    Material,
}

impl Editor {
    pub(super) fn inspector(&mut self, ctx: &Context) {
        egui::SidePanel::right("edit_palette")
            .exact_width(272.0)
            .resizable(false)
            .frame(panel_frame(PANEL, 11, 10))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.palette as u8)
                    .show(ui, |ui| match self.palette {
                        Palette::Terrain => self.terrain_palette(ui),
                        Palette::Objects => self.objects_palette(ui),
                        Palette::Atmosphere => self.sky_palette(ui),
                        Palette::Water => self.water_palette(ui),
                        Palette::Materials => self.materials_palette(ui),
                        Palette::Camera => self.camera_palette(ui),
                        Palette::Output => self.output_palette(ui),
                    });
            });
    }

    fn terrain_palette(&mut self, ui: &mut Ui) {
        section(ui, "TERRAIN LAB");
        ui.checkbox(&mut self.scene.terrain.visible, "Show terrain");
        ui.checkbox(&mut self.scene.terrain.preview_grid, "Preview grid");
        egui::ComboBox::from_id_salt("terrain_detail")
            .selected_text(self.scene.terrain.detail.label())
            .show_ui(ui, |ui| {
                for detail in crate::scene::TerrainDetail::ALL {
                    ui.selectable_value(&mut self.scene.terrain.detail, detail, detail.label());
                }
            });
        number(ui, "Base level", &mut self.scene.terrain.base, -12.0..=12.0);
        number(
            ui,
            "Roughness",
            &mut self.scene.terrain.roughness,
            0.0..=4.0,
        );
        number(
            ui,
            "Ridge frequency",
            &mut self.scene.terrain.frequency,
            0.1..=4.0,
        );
        ui.add_space(8.0);
        self.terrain_generator_ui(ui);
        section(ui, "HILLS");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.scene.terrain.hills.len() < MAX_ITEMS,
                    egui::Button::new("Add Hill"),
                )
                .clicked()
            {
                let index = self.scene.terrain.hills.len();
                let mut hill = Hill::new(
                    "Hill",
                    self.scene.camera.x.clamp(-32.0, 32.0),
                    14.0,
                    5.0,
                    5.0,
                    5.0,
                );
                hill.name = format!("Hill {}", index + 1);
                self.scene.terrain.hills.push(hill);
                self.hill = Some(index);
            }
            if let Some(index) = self.hill
                && ui.button("Delete Hill").clicked()
            {
                self.scene.terrain.hills.remove(index);
                self.hill = None;
            }
        });
        if let Some(hill) = self
            .hill
            .and_then(|index| self.scene.terrain.hills.get_mut(index))
        {
            edit_name(ui, &mut hill.name);
            number(ui, "Center X", &mut hill.x, -32.0..=32.0);
            number(ui, "Center Z", &mut hill.z, -12.0..=52.0);
            number(ui, "Width", &mut hill.width, 0.25..=32.0);
            number(ui, "Depth", &mut hill.depth, 0.25..=32.0);
            number(ui, "Height", &mut hill.height, -24.0..=40.0);
        } else {
            ui.label("Select a hill in the scene list.");
        }
        ui.add_space(8.0);
        section(ui, "SCULPT BRUSH");
        ui.horizontal(|ui| {
            if ui.button("Open Heightmap").clicked() {
                self.mode = ViewMode::Heightmap;
            }
            if ui.button("Clear Strokes").clicked() {
                self.scene.terrain.sculpt.fill(0.0);
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.lower, false, "Raise");
            ui.selectable_value(&mut self.lower, true, "Lower");
        });
        number(ui, "Brush radius", &mut self.brush_radius, 2.0..=14.0);
        number(ui, "Brush strength", &mut self.brush_strength, 0.1..=3.0);
    }

    fn objects_palette(&mut self, ui: &mut Ui) {
        section(ui, "OBJECTS");
        let Some(index) = self.object else {
            ui.label("Choose an object in the scene list.");
            return;
        };
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.scene.objects.len() < MAX_ITEMS,
                    egui::Button::new("Duplicate"),
                )
                .clicked()
            {
                let mut copy = self.scene.objects[index].clone();
                copy.position[0] = (copy.position[0] + 1.5).clamp(-100.0, 100.0);
                copy.name = format!("{} copy", copy.name.chars().take(43).collect::<String>());
                self.scene.objects.push(copy);
                self.object = Some(self.scene.objects.len() - 1);
            }
            if ui.button("Delete").clicked() {
                self.scene.objects.remove(index);
                self.object = None;
            }
        });
        if let Some(index) = self.object {
            ui.horizontal(|ui| {
                if ui.button("◈ Load .mat").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("TerraCry material", &["mat"])
                        .pick_file()
                    {
                        match crate::material_file::load(&path, &self.scene, index) {
                            Ok(object) => {
                                self.scene.objects[index] = object;
                                self.message =
                                    format!("Loaded material {}", super::file_name(&path));
                            }
                            Err(error) => self.message = format!("Material load failed — {error}"),
                        }
                    }
                if ui.button("Overwrite template…").on_hover_text("Choose an existing .template.mat file to replace with this object's material").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .set_title("Choose material template to overwrite")
                        .add_filter("Material template", &["mat"])
                        .pick_file()
                {
                    let is_template = path.file_name().and_then(|name| name.to_str())
                        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".template.mat"));
                    if !is_template {
                        self.message = "Choose an existing .template.mat file".into();
                    } else if rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title("Overwrite material template?")
                        .set_description(format!("This will overwrite the template MAT file:\n{}\n\nThe current object's material will replace its contents.", path.display()))
                        .set_buttons(rfd::MessageButtons::OkCancelCustom("Overwrite".into(), "Cancel".into()))
                        .show() == rfd::MessageDialogResult::Custom("Overwrite".into())
                    {
                        match crate::material_file::save(&path, &self.scene, &self.scene.objects[index]) {
                            Ok(()) => self.message = format!("Overwrote template {}", super::file_name(&path)),
                            Err(error) => self.message = format!("Template overwrite failed — {error}"),
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button("◈ Save .mat").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("TerraCry material", &["mat"])
                        .set_file_name("material.mat")
                        .save_file()
                {
                    let path = super::with_extension(path, "mat");
                    match crate::material_file::save(&path, &self.scene, &self.scene.objects[index])
                    {
                        Ok(()) => {
                            self.message = format!("Saved material {}", super::file_name(&path))
                        }
                        Err(error) => self.message = format!("Material save failed — {error}"),
                    }
                }
            });
        }
        let Some(object) = self
            .object
            .and_then(|index| self.scene.objects.get_mut(index))
        else {
            return;
        };
        super::generated_terrain::object_controls(ui, object);
        egui::CollapsingHeader::new("OBJECT")
            .default_open(true)
            .show(ui, |ui| {
                edit_name(ui, &mut object.name);
                ui.checkbox(&mut object.visible, "Show object");
                ui.label(format!("Shape: {}", object.shape.label()));
                if object.shape == Shape::Cusgon {
                    ui.add(egui::Slider::new(&mut object.cusgon_sides, 3..=32).text("Sides"));
                }
                if object.shape == Shape::Torus {
                    ui.checkbox(&mut object.torus_square_profile, "Square profile")
                        .on_hover_text("Flat top and walls; scale vertically to make a well or tower.");
                }
            });
        ui.add_space(6.0);
        if self.scroll_to_object_material {
            self.object_section = ObjectSection::Material;
            self.scroll_to_object_material = false;
        }
        ui.horizontal_wrapped(|ui| {
            for (section, label) in [
                (ObjectSection::Transform, "Transform"),
                (ObjectSection::Procedural, "Procedural Texture"),
                (ObjectSection::Image, "Image Texture"),
                (ObjectSection::Material, "Object Material"),
            ] {
                ui.selectable_value(&mut self.object_section, section, label);
            }
        });
        ui.add_space(6.0);
        if self.object_section == ObjectSection::Material {
            section(ui, "OBJECT MATERIAL");
            ui.menu_button("Apply material preset…", |ui| {
                for &name in crate::material_presets::PRESETS {
                    if ui.button(name).clicked() {
                        crate::material_presets::apply(object, name);
                        ui.close();
                    }
                }
            });
            ui.small("Presets replace the current material; edit the settings below to refine it.");
            if object.material.image.is_some() {
                color(ui, "Diffuse color (texture tint)", &mut object.material.image_tint);
                ui.small("White keeps the image's original colors.");
            } else {
                color(ui, "Diffuse color", &mut object.color);
            }
            number(ui, "Ambience", &mut object.material.ambient, 0.0..=1.0);
            let mut separate_ambient = object.material.ambient_color.is_some();
            if ui
                .checkbox(&mut separate_ambient, "Separate ambient color")
                .changed()
            {
                let diffuse_color = if object.material.image.is_some() {
                    object.material.image_tint
                } else {
                    object.color
                };
                object.material.ambient_color = separate_ambient.then_some(diffuse_color);
            }
            if let Some(ambient_color) = &mut object.material.ambient_color {
                color(ui, "Ambient color", ambient_color);
            }
            number(ui, "Diffusion", &mut object.material.diffuse, 0.0..=1.0);
            number(ui, "Specularity", &mut object.material.specular, 0.0..=1.0);
            color(ui, "Specular color", &mut object.material.specular_color);
            number(ui, "Shininess", &mut object.material.shininess, 1.0..=256.0);
            if object.material.roughness_map.is_some() {
                ui.small("The roughness map controls highlight sharpness while it is loaded.");
            }
            number(ui, "Reflection", &mut object.material.reflection, 0.0..=1.0);
            number(
                ui,
                "Metallicity",
                &mut object.material.metallicity,
                0.0..=1.0,
            );
            number(
                ui,
                "Transparency",
                &mut object.material.transparency,
                0.0..=1.0,
            );
            color(
                ui,
                "Transparent color",
                &mut object.material.transparent_color,
            );
            number(
                ui,
                "Refraction index",
                &mut object.material.refraction,
                1.0..=3.0,
            );
            ui.add_space(8.0);
        }
        if self.object_section == ObjectSection::Image {
            section(ui, "IMAGE TEXTURE");
            ui.horizontal(|ui| {
                use crate::image_material::Mapping;
                ui.add_sized([108.0, 18.0], egui::Label::new("Mapping"));
                let selected = match object.material.mapping {
                    Mapping::Planar => "Planar",
                    Mapping::Box => "Box",
                    Mapping::Triplanar => "Triplanar",
                };
                egui::ComboBox::from_id_salt("image_mapping")
                    .width(112.0)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (value, label, help) in [
                            (Mapping::Planar, "Planar", "Projects from above; suited to floors."),
                            (Mapping::Box, "Box", "Projects separately onto each face; suited to boxes."),
                            (Mapping::Triplanar, "Triplanar", "Blends three projections; suited to curved shapes."),
                        ] {
                            ui.selectable_value(&mut object.material.mapping, value, label)
                                .on_hover_text(help);
                        }
                    })
                    .response
                    .on_hover_text("How images wrap around the object. Choose Box for cubes or Triplanar for curved shapes.");
            });
            if ui.button("Load texture folder…").clicked()
                && let Some(path) = rfd::FileDialog::new().pick_folder()
            {
                match crate::image_material::load_folder(&path, &mut object.material) {
                    Ok(()) => {
                        self.message = "Loaded color, normal, roughness and height maps".into()
                    }
                    Err(error) => self.message = format!("Texture folder import failed — {error}"),
                }
            }
            texture_scale(ui, &mut object.material.pattern_scale);
            ui.checkbox(
                &mut object.material.scale_with_object,
                "Scale material with object",
            );
            if ui.button("Load color image…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Color image", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                match crate::image_material::ImageMaterial::load(&path) {
                    Ok(image) => object.material.image = Some(image),
                    Err(error) => self.message = format!("Image load failed — {error}"),
                }
            }
            if object.material.image.is_some() {
                ui.small("Repeating color map (up to 512 px). Embedded in saved files.");
                if ui.button("Remove image").clicked() {
                    object.material.image = None;
                }
            }
            for (label, map) in [
                ("Normal map", &mut object.material.normal_map),
                ("Roughness map", &mut object.material.roughness_map),
                ("Displacement (bump only)", &mut object.material.height_map),
            ] {
                ui.label(label);
                ui.horizontal(|ui| {
                    if ui.button(format!("Load {label}…")).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Image map", &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        match crate::image_material::ImageMaterial::load(&path) {
                            Ok(image) => *map = Some(image),
                            Err(error) => self.message = format!("Map load failed — {error}"),
                        }
                    }
                    if map.is_some() && ui.button("Remove").clicked() {
                        *map = None;
                    }
                });
            }
            number(
                ui,
                "Normal strength",
                &mut object.material.normal_strength,
                0.0..=2.0,
            );
            ui.checkbox(
                &mut object.material.normal_flip_green,
                "Flip normal green channel",
            );
            number(
                ui,
                "Height relief",
                &mut object.material.height_strength,
                0.0..=1.0,
            );
            ui.small("Maps share the selected mapping and texture scale. Roughness changes highlights. Height relief does not change geometry.");
        }
        if self.object_section == ObjectSection::Procedural {
            section(ui, "PROCEDURAL TEXTURE");
            ui.checkbox(
                &mut object.material.scale_with_object,
                "Scale material with object",
            )
            .on_hover_text("Keep the texture proportions when the object is resized.");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut object.material.pattern, TexturePattern::Solid, "Solid");
                ui.selectable_value(
                    &mut object.material.pattern,
                    TexturePattern::Checker,
                    "Checker",
                );
                ui.selectable_value(
                    &mut object.material.pattern,
                    TexturePattern::Marble,
                    "Marble",
                );
            });
            if object.material.pattern != TexturePattern::Solid
                || object.material.normal_map.is_some()
                || object.material.roughness_map.is_some()
                || object.material.height_map.is_some()
            {
                color(ui, "Second color", &mut object.material.pattern_color);
                texture_scale(ui, &mut object.material.pattern_scale);
                number(ui, "Bump", &mut object.material.bump, 0.0..=1.0);
            }
            ui.add_space(8.0);
        }
        if self.object_section == ObjectSection::Transform {
            section(ui, "POSITION");
            for (axis, value) in ["X", "Y", "Z"].into_iter().zip(&mut object.position) {
                ui.horizontal(|ui| {
                    ui.add_sized([108.0, 18.0], egui::Label::new(axis));
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.02)
                            .range(-100.0..=100.0)
                            .max_decimals(3),
                    )
                    .on_hover_text("Drag for small adjustments; click to type an exact position.");
                });
            }
            ui.add_space(8.0);
            section(ui, "SCALE");
            coordinates(ui, &mut object.scale, 0.1..=16.0);
            ui.add_space(8.0);
            section(ui, "ROTATION (DEGREES)");
            coordinates(ui, &mut object.rotation, -180.0..=180.0);
        }
    }

    pub(super) fn add_object(&mut self, shape: Shape) {
        let camera = self.scene.camera;
        let (sine, cosine) = camera.yaw.to_radians().sin_cos();
        let x = (camera.x + sine * 9.0).clamp(-100.0, 100.0);
        let z = (camera.z + cosine * 9.0).clamp(-100.0, 100.0);
        let mut y = camera.y - 0.5;
        if self.scene.terrain.visible {
            y = y.max(self.scene.terrain.height_at(x, z) + 1.0);
        }
        if self.scene.water.visible {
            y = y.max(self.scene.water.level + 1.0);
        }
        self.scene
            .objects
            .push(Object::new(shape, [x, y.clamp(-100.0, 100.0), z]));
        self.object = Some(self.scene.objects.len() - 1);
        if self.mode == ViewMode::Heightmap {
            self.mode = ViewMode::Wireframe;
        }
    }

    fn sky_palette(&mut self, ui: &mut Ui) {
        let sky = &mut self.scene.sky;
        section(ui, "SKY & FOG");
        color(ui, "Zenith", &mut sky.zenith);
        color(ui, "Horizon", &mut sky.horizon);
        number(ui, "Diffuse sky fill", &mut sky.diffuse_fill, 0.0..=1.0);
        ui.small("Sky fill adds unoccluded light. Keep low indoors; 0 preserves classic ambience.");
        number(ui, "Cloud cover", &mut sky.clouds, 0.0..=1.0);
        ui.horizontal(|ui| {
            ui.label("Cloud seed");
            ui.add(egui::DragValue::new(&mut sky.cloud_seed));
            if ui.button("New pattern").clicked() {
                sky.cloud_seed = sky.cloud_seed.wrapping_add(1);
            }
        });
        number(ui, "Haze density", &mut sky.haze, 0.0..=0.15);
        ui.add_space(8.0);
        section(ui, "SUN");
        color(ui, "Sun color", &mut sky.sun_color);
        number(ui, "Azimuth", &mut sky.sun_azimuth, -180.0..=180.0);
        number(ui, "Elevation", &mut sky.sun_elevation, -12.0..=90.0);
        number(ui, "Glow", &mut sky.sun_glow, 0.0..=1.0);
        self.lights_palette(ui);
    }

    fn water_palette(&mut self, ui: &mut Ui) {
        let water = &mut self.scene.water;
        section(ui, "WATER PLANE");
        ui.checkbox(&mut water.visible, "Show water");
        color(ui, "Water color", &mut water.color);
        number(ui, "Water level", &mut water.level, -15.0..=15.0);
        number(ui, "Ripple strength", &mut water.ripple, 0.0..=5.0);
        number(ui, "Ripple scale", &mut water.ripple_scale, 0.1..=4.0);
        ui.horizontal(|ui| {
            ui.label("Ripple seed");
            ui.add(egui::DragValue::new(&mut water.ripple_seed));
            if ui.button("New pattern").clicked() {
                water.ripple_seed = water.ripple_seed.wrapping_add(1);
            }
        });
        number(ui, "Reflection", &mut water.reflection, 0.0..=1.0);
        self.surface_material_editor(ui, false);
    }

    fn materials_palette(&mut self, ui: &mut Ui) {
        if self.object.is_some() {
            self.objects_palette(ui);
            ui.separator();
        } else {
            ui.label("Select an object to edit its image material maps.");
        }
        let material = &mut self.scene.materials;
        section(ui, "MATERIALS LAB");
        color(ui, "Grass", &mut material.grass);
        color(ui, "Stone", &mut material.stone);
        color(ui, "Sand", &mut material.sand);
        number(ui, "Rockiness", &mut material.rockiness, 0.0..=3.0);
        number(ui, "Beach width", &mut material.beach_width, 0.01..=5.0);
        ui.add_space(8.0);
        section(ui, "LIGHT RESPONSE");
        number(ui, "Ambient", &mut material.ambient, 0.0..=1.0);
        number(ui, "Diffuse", &mut material.diffuse, 0.0..=1.0);
        self.surface_material_editor(ui, true);
    }

    /// Edit a terrain or water material using the same MAT format as objects.
    fn surface_material_editor(&mut self, ui: &mut Ui, terrain: bool) {
        ui.add_space(12.0);
        section(
            ui,
            if terrain {
                "TERRAIN TEXTURE"
            } else {
                "WATER TEXTURE"
            },
        );
        let current = if terrain {
            &self.scene.terrain_surface
        } else {
            &self.scene.water_surface
        };
        let mut enabled = current.is_some();
        if ui.checkbox(&mut enabled, "Use surface material").changed() {
            let slot = if terrain {
                &mut self.scene.terrain_surface
            } else {
                &mut self.scene.water_surface
            };
            *slot = enabled.then(|| crate::scene::SurfaceMaterial {
                color: if terrain {
                    self.scene.materials.grass
                } else {
                    self.scene.water.color
                },
                material: crate::scene::ObjectMaterial::default(),
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Load .mat…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("TerraCry material", &["mat"])
                    .pick_file()
            {
                match crate::material_file::load_surface(&path, &self.scene) {
                    Ok(surface) => {
                        if terrain {
                            self.scene.terrain_surface = Some(surface);
                        } else {
                            self.scene.water_surface = Some(surface);
                        }
                        self.message = format!("Loaded material {}", super::file_name(&path));
                    }
                    Err(error) => self.message = format!("Material load failed — {error}"),
                }
            }
            let surface = if terrain {
                &self.scene.terrain_surface
            } else {
                &self.scene.water_surface
            };
            if ui
                .add_enabled(surface.is_some(), egui::Button::new("Save .mat…"))
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("TerraCry material", &["mat"])
                    .set_file_name("material.mat")
                    .save_file()
                && let Some(surface) = surface
            {
                let path = super::with_extension(path, "mat");
                match crate::material_file::save_surface(&path, &self.scene, surface) {
                    Ok(()) => self.message = format!("Saved material {}", super::file_name(&path)),
                    Err(error) => self.message = format!("Material save failed — {error}"),
                }
            }
        });
        let slot = if terrain {
            &mut self.scene.terrain_surface
        } else {
            &mut self.scene.water_surface
        };
        let Some(surface) = slot else {
            return;
        };
        if surface.material.image.is_some() {
            color(ui, "Texture tint", &mut surface.material.image_tint);
            ui.small("White keeps the image's original colors.");
        } else {
            color(ui, "Base color", &mut surface.color);
        }
        let material = &mut surface.material;
        ui.horizontal(|ui| {
            for (pattern, label) in [
                (TexturePattern::Solid, "Solid"),
                (TexturePattern::Checker, "Checker"),
                (TexturePattern::Marble, "Marble"),
            ] {
                ui.selectable_value(&mut material.pattern, pattern, label);
            }
        });
        if material.pattern != TexturePattern::Solid {
            color(ui, "Second color", &mut material.pattern_color);
        }
        texture_scale(ui, &mut material.pattern_scale);
        ui.horizontal(|ui| {
            use crate::image_material::Mapping;
            ui.label("Mapping");
            egui::ComboBox::from_id_salt(if terrain {
                "terrain_mapping"
            } else {
                "water_mapping"
            })
            .selected_text(match material.mapping {
                Mapping::Planar => "Planar",
                Mapping::Box => "Box",
                Mapping::Triplanar => "Triplanar",
            })
            .show_ui(ui, |ui| {
                for (mapping, label) in [
                    (Mapping::Planar, "Planar"),
                    (Mapping::Box, "Box"),
                    (Mapping::Triplanar, "Triplanar"),
                ] {
                    ui.selectable_value(&mut material.mapping, mapping, label);
                }
            });
        });
        if ui.button("Load texture folder…").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_folder()
        {
            match crate::image_material::load_folder(&path, material) {
                Ok(()) => self.message = "Loaded texture maps".into(),
                Err(error) => self.message = format!("Texture folder import failed — {error}"),
            }
        }
        for (label, map) in [
            ("Color", &mut material.image),
            ("Normal", &mut material.normal_map),
            ("Roughness", &mut material.roughness_map),
            ("Height", &mut material.height_map),
        ] {
            ui.horizontal(|ui| {
                if ui.button(format!("Load {label}…")).clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Image", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    match crate::image_material::ImageMaterial::load(&path) {
                        Ok(image) => *map = Some(image),
                        Err(error) => self.message = format!("Image load failed — {error}"),
                    }
                }
                if map.is_some() && ui.button(format!("Remove {label}")).clicked() {
                    *map = None;
                }
            });
        }
        number(
            ui,
            "Normal strength",
            &mut material.normal_strength,
            0.0..=2.0,
        );
        ui.checkbox(&mut material.normal_flip_green, "Flip normal green channel");
        number(
            ui,
            "Height relief",
            &mut material.height_strength,
            0.0..=1.0,
        );
        number(ui, "Bump", &mut material.bump, 0.0..=1.0);
        number(ui, "Ambient", &mut material.ambient, 0.0..=1.0);
        number(ui, "Diffuse", &mut material.diffuse, 0.0..=1.0);
        number(ui, "Specular", &mut material.specular, 0.0..=1.0);
        number(ui, "Shininess", &mut material.shininess, 1.0..=256.0);
        number(ui, "Reflection", &mut material.reflection, 0.0..=1.0);
        ui.small("Textures repeat in world space. Height maps affect shading, not geometry.");
    }

    fn camera_palette(&mut self, ui: &mut Ui) {
        section(ui, "CAMERA");
        let camera = &mut self.scene.camera;
        number(ui, "Position X", &mut camera.x, -100.0..=100.0);
        number(ui, "Position Y", &mut camera.y, -100.0..=100.0);
        number(ui, "Position Z", &mut camera.z, -100.0..=100.0);
        number(ui, "Yaw", &mut camera.yaw, -180.0..=180.0);
        number(ui, "Pitch", &mut camera.pitch, -88.0..=88.0);
        number(ui, "Field of view", &mut camera.fov, 15.0..=100.0);
        ui.add_space(8.0);
        if ui.button("Reset Camera").clicked() {
            *camera = Camera::default();
        }
    }

    fn output_palette(&mut self, ui: &mut Ui) {
        section(ui, "RENDER STYLE");
        egui::ComboBox::from_id_salt("render_style")
            .selected_text(self.scene.render_style.label())
            .show_ui(ui, |ui| {
                for style in crate::render_style::RenderStyle::ALL {
                    ui.selectable_value(&mut self.scene.render_style, style, style.label());
                }
            });
        ui.label(self.scene.render_style.description());
        ui.small("Experimental looks • switch to Original to compare");
        ui.add_space(10.0);

        section(ui, "RENDER SIZE");
        for (label, value) in [
            ("Width", &mut self.scene.width),
            ("Height", &mut self.scene.height),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([108.0, 18.0], egui::Label::new(label));
                ui.add(
                    egui::DragValue::new(value)
                        .range(MIN_IMAGE_SIZE..=MAX_IMAGE_SIZE)
                        .speed(2.0)
                        .suffix(" px"),
                );
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Maximum ray depth");
            ui.add(egui::DragValue::new(&mut self.scene.ray_depth).range(1..=8));
        });
        section(ui, "ANTIALIASING (EXPORT)");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.scene.antialiasing, Antialiasing::None, "None");
            ui.selectable_value(
                &mut self.scene.antialiasing,
                Antialiasing::Regular,
                "Adaptive 2×2",
            );
            ui.selectable_value(&mut self.scene.antialiasing, Antialiasing::Fine, "Full 3×3");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (label, width, height) in
                [("4:3", 800, 600), ("16:9", 1280, 720), ("Square", 800, 800)]
            {
                if ui.button(label).clicked() {
                    self.scene.width = width;
                    self.scene.height = height;
                }
            }
        });
    }
}

fn number(ui: &mut Ui, label: &str, value: &mut f32, range: RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.add_sized([108.0, 18.0], egui::Label::new(label));
        ui.add(egui::Slider::new(value, range).max_decimals(3));
    });
}

fn coordinates(ui: &mut Ui, values: &mut [f32; 3], range: RangeInclusive<f32>) {
    for (label, value) in ["X", "Y", "Z"].into_iter().zip(values) {
        number(ui, label, value, range.clone());
    }
}

pub(super) fn color(ui: &mut Ui, label: &str, rgb: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        ui.add_sized([108.0, 18.0], egui::Label::new(label));
        // The widget converts through HSV even when idle; commit only user edits.
        let mut edited = *rgb;
        if ui.color_edit_button_rgb(&mut edited).changed() {
            *rgb = edited;
        }
    });
}

fn edit_name(ui: &mut Ui, name: &mut String) {
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(
            egui::TextEdit::singleline(name)
                .char_limit(48)
                .desired_width(165.0),
        );
    });
}

/// Display ten units per stored texture frequency, preserving saved appearances.
/// Logarithmic dragging gives finer control over large, slowly repeating textures.
fn texture_scale(ui: &mut Ui, frequency: &mut f32) {
    let mut displayed = *frequency * 10.0;
    ui.horizontal(|ui| {
        ui.add_sized([108.0, 18.0], egui::Label::new("Texture scale"));
        if ui
            .add(
                egui::Slider::new(&mut displayed, 0.1..=200.0)
                    .logarithmic(true)
                    .max_decimals(2),
            )
            .on_hover_text("Lower values make larger textures. 10 equals the previous scale of 1.")
            .changed()
        {
            *frequency = displayed / 10.0;
        }
    });
}
