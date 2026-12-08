//! Starting materials for objects in the editor.
//!
//! Applying a preset replaces only the object's color and material, leaving its
//! geometry intact. The effects use the existing procedural textures and lighting;
//! they are editable starting points rather than new physical shading models.
use crate::scene::{Object, ObjectMaterial, TexturePattern};

pub const PRESETS: &[&str] = &[
    "Water",
    "Metallic",
    "Silver",
    "Lava / Magma",
    "Acid",
    "Marble white",
    "Marble black",
    "Sun-like",
    "Fuzzy",
    "Grass",
    "Clear glass",
    "Blue glass",
    "Diamond",
    "Gold",
    "Copper",
    "Obsidian",
    "Sandstone",
];

/// Apply a named preset. Unknown names leave the object unchanged.
pub fn apply(object: &mut Object, name: &str) {
    let mut m = ObjectMaterial::default();
    let color = match name {
        "Water" => {
            m.reflection = 0.04;
            m.transparency = 0.92;
            m.refraction = 1.33;
            m.transparent_color = [0.9, 0.97, 1.0];
            m.specular = 0.8;
            m.shininess = 100.0;
            [0.16, 0.48, 0.61]
        }
        "Metallic" => {
            m.reflection = 0.68;
            m.metallicity = 0.85;
            m.specular = 0.8;
            m.shininess = 70.0;
            [0.58, 0.36, 0.18]
        }
        "Silver" => {
            m.reflection = 0.8;
            m.metallicity = 1.0;
            m.specular = 0.9;
            m.shininess = 120.0;
            [0.83, 0.85, 0.88]
        }
        "Lava / Magma" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [1.0, 0.36, 0.01];
            m.pattern_scale = 3.0;
            m.bump = 0.5;
            m.ambient = 0.85;
            m.diffuse = 0.4;
            [0.12, 0.025, 0.01]
        }
        "Acid" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.85, 1.0, 0.05];
            m.pattern_scale = 4.0;
            m.bump = 0.12;
            m.reflection = 0.25;
            m.specular_color = [0.7, 1.0, 0.35];
            m.specular = 0.8;
            [0.03, 0.72, 0.06]
        }
        "Marble white" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.48, 0.5, 0.53];
            m.pattern_scale = 2.0;
            m.specular = 0.45;
            m.reflection = 0.1;
            [0.92, 0.91, 0.87]
        }
        "Marble black" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.48, 0.48, 0.46];
            m.pattern_scale = 2.0;
            m.specular = 0.5;
            m.reflection = 0.15;
            [0.035, 0.04, 0.05]
        }
        "Sun-like" => {
            m.ambient = 1.0;
            m.diffuse = 0.0;
            m.specular = 0.0;
            [1.0, 0.76, 0.25]
        }
        "Fuzzy" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.52, 0.3, 0.16];
            m.pattern_scale = 18.0;
            m.bump = 0.7;
            m.specular = 0.03;
            m.ambient = 0.5;
            [0.72, 0.49, 0.3]
        }
        "Grass" => {
            m.specular = 0.05;
            [0.3, 0.48, 0.09]
        }
        "Clear glass" => {
            m.transparency = 0.94;
            m.reflection = 0.04;
            m.refraction = 1.52;
            m.specular = 0.8;
            m.shininess = 120.0;
            [0.95, 0.97, 1.0]
        }
        "Blue glass" => {
            m.transparency = 0.88;
            m.reflection = 0.06;
            m.refraction = 1.52;
            m.transparent_color = [0.64, 0.83, 1.0];
            m.specular = 0.8;
            m.shininess = 120.0;
            [0.3, 0.55, 0.8]
        }
        "Diamond" => {
            m.transparency = 0.8;
            m.reflection = 0.17;
            m.refraction = 2.42;
            m.specular = 1.0;
            m.shininess = 180.0;
            [0.95, 0.98, 1.0]
        }
        "Gold" => {
            m.reflection = 0.75;
            m.metallicity = 1.0;
            m.specular = 0.8;
            m.specular_color = [1.0, 0.77, 0.35];
            m.shininess = 90.0;
            [0.95, 0.67, 0.22]
        }
        "Copper" => {
            m.reflection = 0.7;
            m.metallicity = 1.0;
            m.specular = 0.8;
            m.specular_color = [1.0, 0.65, 0.45];
            m.shininess = 75.0;
            [0.8, 0.38, 0.2]
        }
        "Obsidian" => {
            m.reflection = 0.3;
            m.specular = 0.65;
            m.shininess = 110.0;
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.14, 0.1, 0.18];
            m.pattern_scale = 1.5;
            [0.025, 0.025, 0.04]
        }
        "Sandstone" => {
            m.pattern = TexturePattern::Marble;
            m.pattern_color = [0.5, 0.28, 0.15];
            m.pattern_scale = 5.0;
            m.bump = 0.35;
            m.specular = 0.05;
            m.shininess = 8.0;
            [0.76, 0.55, 0.35]
        }
        _ => return,
    };
    object.color = color;
    object.material = m;
}

#[cfg(test)]
#[path = "../Testing/unit/material_presets.rs"]
mod tests;
