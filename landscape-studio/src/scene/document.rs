//! Scene file serialization and validation.
//!
//! Reads legacy version 1 JSON and compact version 2 JSON with shared PNG assets.
//! Saves atomically, streams JSON output and validates all restored scene values.
use super::*;
use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::Path,
};

#[derive(Serialize, Deserialize)]
struct SceneFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<String>,
    version: u32,
    scene: Scene,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    textures: Vec<texture_storage::TextureAsset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    texture_bindings: Vec<texture_storage::TextureBinding>,
}

// Accommodate existing pretty-printed pixel arrays, including the 86 MiB Orbs
// document. New texture assets are additionally bounded before PNG decoding.
const MAX_SCENE_BYTES: u64 = 512 * 1024 * 1024;

impl Scene {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        if file.metadata()?.len() > MAX_SCENE_BYTES {
            return Err(io::Error::other("Scene file exceeds 512 MiB"));
        }
        let input = BufReader::new(file).take(MAX_SCENE_BYTES + 1);
        let mut document: SceneFile = serde_json::from_reader(input).map_err(io::Error::other)?;
        if document
            .format
            .as_deref()
            .is_some_and(|format| format != "landscape-studio-scene")
        {
            return Err(io::Error::other("Unsupported scene format"));
        }
        if !matches!(document.version, 1 | 2) {
            return Err(io::Error::other(format!(
                "Unsupported scene version {}",
                document.version
            )));
        }
        if document.version == 1 {
            if !document.textures.is_empty() || !document.texture_bindings.is_empty() {
                return Err(io::Error::other("Texture assets require scene version 2"));
            }
        } else {
            texture_storage::unpack(
                &mut document.scene,
                document.textures,
                document.texture_bindings,
            )?;
        }
        document.scene.validate()?;
        Ok(document.scene)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        let mut scene = self.clone();
        let (textures, texture_bindings) = texture_storage::pack(&mut scene)?;
        let document = SceneFile {
            format: path
                .extension()
                .and_then(|extension| extension.to_str())
                .filter(|extension| extension.eq_ignore_ascii_case("terra"))
                .map(|_| "landscape-studio-scene".into()),
            version: 2,
            scene,
            textures,
            texture_bindings,
        };
        crate::file_output::write(path, |writer| {
            serde_json::to_writer_pretty(&mut *writer, &document).map_err(io::Error::other)?;
            writer.write_all(b"\n")
        })
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        let size = MIN_IMAGE_SIZE..=MAX_IMAGE_SIZE;
        let terrain = &self.terrain;
        let position = -100.0..=100.0;
        let valid = (1..=8).contains(&self.ray_depth)
            && size.contains(&self.width)
            && size.contains(&self.height)
            && terrain.sculpt.len() == GRID_SIZE * GRID_SIZE
            && terrain.sculpt.iter().all(|v| (-24.0..=24.0).contains(v))
            && terrain.hills.len() <= MAX_ITEMS
            && terrain.hills.iter().all(|h| {
                position.contains(&h.x)
                    && position.contains(&h.z)
                    && (0.25..=32.0).contains(&h.width)
                    && (0.25..=32.0).contains(&h.depth)
                    && (-24.0..=40.0).contains(&h.height)
            })
            && self.lights.len() <= MAX_LIGHTS
            && self.lights.iter().all(PointLight::valid)
            && self.objects.len() <= MAX_ITEMS
            && self.objects.iter().all(|o| {
                (match (&o.terrain, o.shape) {
                    (Some(recipe), Shape::Terrain) => recipe.valid(),
                    (None, Shape::Terrain) | (Some(_), _) => false,
                    (None, _) => true,
                }) && [
                    &o.material.image,
                    &o.material.normal_map,
                    &o.material.roughness_map,
                    &o.material.height_map,
                ]
                .iter()
                .all(|map| map.as_ref().is_none_or(|image| image.valid()))
                    && (0.0..=2.0).contains(&o.material.normal_strength)
                    && (0.0..=1.0).contains(&o.material.height_strength)
                    && (3..=32).contains(&o.cusgon_sides)
                    && o.position.iter().all(|v| position.contains(v))
                    && o.scale.iter().all(|v| (0.1..=16.0).contains(v))
                    && o.rotation.iter().all(|v| (-180.0..=180.0).contains(v))
                    && [o.material.ambient, o.material.diffuse, o.material.specular]
                        .iter()
                        .all(|v| (0.0..=1.0).contains(v))
                    && (1.0..=256.0).contains(&o.material.shininess)
                    && (0.0..=1.0).contains(&o.material.metallicity)
                    && (0.0..=1.0).contains(&o.material.reflection)
                    && (0.0..=1.0).contains(&o.material.transparency)
                    && (1.0..=3.0).contains(&o.material.refraction)
                    && (0.01..=20.0).contains(&o.material.pattern_scale)
                    && (0.0..=1.0).contains(&o.material.bump)
            })
            && [self.camera.x, self.camera.y, self.camera.z]
                .iter()
                .all(|v| position.contains(v))
            && (-180.0..=180.0).contains(&self.camera.yaw)
            && (-88.0..=88.0).contains(&self.camera.pitch)
            && (15.0..=100.0).contains(&self.camera.fov)
            && (-15.0..=15.0).contains(&self.water.level)
            && (0.1..=4.0).contains(&self.water.ripple_scale)
            && (0.01..=5.0).contains(&self.materials.beach_width)
            && (0.0..=1.0).contains(&self.sky.diffuse_fill)
            && (0.0..=0.15).contains(&self.sky.haze)
            && (-180.0..=180.0).contains(&self.sky.sun_azimuth)
            && (-12.0..=90.0).contains(&self.sky.sun_elevation);
        if !valid {
            return Err(io::Error::other("Scene contains out-of-range values"));
        }
        let parameters = [
            terrain.base,
            terrain.roughness,
            terrain.frequency,
            self.water.ripple,
            self.water.reflection,
            self.sky.sun_glow,
            self.sky.clouds,
            self.materials.rockiness,
            self.materials.ambient,
            self.materials.diffuse,
        ];
        let colors = [
            self.sky.horizon,
            self.sky.zenith,
            self.sky.sun_color,
            self.water.color,
            self.materials.grass,
            self.materials.stone,
            self.materials.sand,
        ]
        .into_iter()
        .chain(self.objects.iter().flat_map(|object| {
            [
                object.color,
                object.material.image_tint,
                object.material.pattern_color,
                object.material.transparent_color,
                object.material.specular_color,
                object.material.ambient_color.unwrap_or(object.color),
            ]
        }));
        if parameters.into_iter().any(|v| !position.contains(&v))
            || colors.flatten().any(|v| !(0.0..=1.0).contains(&v))
        {
            return Err(io::Error::other(
                "Scene contains invalid material or environment values",
            ));
        }
        for surface in [&self.terrain_surface, &self.water_surface]
            .into_iter()
            .flatten()
        {
            crate::material_file::validate_surface(self, surface)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../Testing/unit/scene_storage.rs"]
mod tests;
