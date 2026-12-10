//! Portable image color textures for object materials. Imports PNG/JPEG images,
//! limits working resolution to 512 pixels, and embeds RGB data in saved files.
//! Repeating X/Z planar mapping is intended for floors and tile surfaces.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageMaterial {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl ImageMaterial {
    pub fn load(path: &Path) -> Result<Self, image::ImageError> {
        let image = image::ImageReader::open(path)?
            .decode()?
            .thumbnail(512, 512)
            .to_rgb8();
        Ok(Self {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        })
    }

    pub fn valid(&self) -> bool {
        (1..=512).contains(&self.width)
            && (1..=512).contains(&self.height)
            && self.pixels.len() == self.width as usize * self.height as usize * 3
    }

    /// Wrap negative and positive coordinates to repeat the image seamlessly.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        if !self.valid() {
            return [1.0; 3];
        }
        let x = ((u.rem_euclid(1.0) * self.width as f32) as u32).min(self.width - 1);
        let y = ((v.rem_euclid(1.0) * self.height as f32) as u32).min(self.height - 1);
        let i = ((y * self.width + x) * 3) as usize;
        std::array::from_fn(|c| self.pixels[i + c] as f32 / 255.0)
    }
}

#[cfg(test)]
#[path = "../Testing/unit/image_material.rs"]
mod tests;

/// Import one complete PNG/JPEG texture set atomically. Reject ambiguous folders
/// rather than silently mixing maps from different materials. EXR and unrelated
/// maps (AO, specular, glossiness) are ignored.
pub fn load_folder(path: &Path, material: &mut crate::scene::ObjectMaterial) -> Result<(), String> {
    let mut candidates: [Vec<std::path::PathBuf>; 4] = Default::default();
    let labels = ["color/albedo", "normal", "roughness", "height/displacement"];
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !["png", "jpg", "jpeg"].contains(&extension.as_str()) {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let tokens: Vec<_> = name.split(|c: char| !c.is_ascii_alphanumeric()).collect();
        let aliases: [&[&str]; 4] = [
            &["albedo", "basecolor", "diffuse", "color", "colour"],
            &["normal", "normalgl", "normaldx", "nor", "nrm"],
            &["roughness", "rough"],
            &["displacement", "height", "disp"],
        ];
        for (index, aliases) in aliases.iter().enumerate() {
            if tokens.iter().any(|token| aliases.contains(token)) {
                candidates[index].push(path.clone());
            }
        }
    }
    for (index, paths) in candidates.iter().enumerate() {
        if paths.len() != 1 {
            return Err(format!(
                "Expected one {} image, found {}. Choose a folder with one complete texture set.",
                labels[index],
                paths.len()
            ));
        }
    }
    let maps = candidates
        .iter()
        .map(|paths| ImageMaterial::load(&paths[0]).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut maps = maps.into_iter();
    material.image = maps.next();
    material.normal_map = maps.next();
    material.roughness_map = maps.next();
    material.height_map = maps.next();
    material.normal_flip_green = candidates[1][0]
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token == "normaldx" || token == "dx" || token == "directx");
    Ok(())
}

/// Projection used by all image channels; legacy documents retain planar mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mapping {
    #[default]
    Planar,
    Box,
    Triplanar,
}
