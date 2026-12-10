//! Serializable scene settings, defaults, geometry and document persistence.
//!
//! Terrain stores a backward-compatible detail profile plus editable hills and
//! sculpt samples. File validation lives in scene/document.rs; procedural relief
//! lives in scene/terrain_detail.rs. Scene values are shared by preview and export.
mod document;
mod generated_terrain;
pub use generated_terrain::{
    HeightField, Landform, TERRAIN_RESOLUTION, TerrainRecipe, TerrainSize,
};
mod lighting;
mod texture_storage;
pub use lighting::{MAX_LIGHTS, PointLight};
mod terrain_detail;
pub use terrain_detail::TerrainDetail;

use serde::{Deserialize, Serialize};

pub const GRID_SIZE: usize = 65;
pub const X_MIN: f32 = -32.0;
pub const Z_MIN: f32 = -12.0;
pub const GRID_SPAN: f32 = (GRID_SIZE - 1) as f32;
pub const MAX_ITEMS: usize = 32;
pub const MIN_IMAGE_SIZE: u32 = 64;
pub const MAX_IMAGE_SIZE: u32 = 2400;

/// A reusable color and material, shared by objects, terrain and water.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceMaterial {
    pub color: [f32; 3],
    pub material: ObjectMaterial,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub render_style: crate::render_style::RenderStyle,
    pub terrain: Terrain,
    pub water: Water,
    pub sky: Sky,
    pub camera: Camera,
    pub materials: Materials,
    pub objects: Vec<Object>,
    pub lights: Vec<PointLight>,
    pub terrain_surface: Option<SurfaceMaterial>,
    pub water_surface: Option<SurfaceMaterial>,
    pub antialiasing: Antialiasing,
    pub ray_depth: u8,
    pub width: u32,
    pub height: u32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            render_style: crate::render_style::RenderStyle::default(),
            terrain: Terrain::default(),
            water: Water::default(),
            sky: Sky::default(),
            camera: Camera::default(),
            materials: Materials::default(),
            objects: Vec::new(),
            lights: Vec::new(),
            terrain_surface: None,
            water_surface: None,
            antialiasing: Antialiasing::Regular,
            ray_depth: 5,
            width: 800,
            height: 600,
        }
    }
}

impl Scene {
    pub fn blank() -> Self {
        Self {
            terrain: Terrain {
                base: 0.0,
                roughness: 0.0,
                hills: Vec::new(),
                preview_grid: true,
                ..Terrain::default()
            },
            water: Water {
                visible: false,
                ..Water::default()
            },
            sky: Sky {
                horizon: [0.74, 0.77, 0.79],
                zenith: [0.43, 0.53, 0.62],
                sun_elevation: 73.0,
                sun_glow: 0.0,
                haze: 0.037,
                clouds: 0.0,
                ..Sky::default()
            },
            materials: Materials {
                grass: [1.0; 3],
                stone: [0.74; 3],
                ambient: 0.72,
                diffuse: 0.28,
                ..Materials::default()
            },
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terrain {
    pub visible: bool,
    pub preview_grid: bool,
    pub base: f32,
    pub roughness: f32,
    pub detail: TerrainDetail,
    pub frequency: f32,
    pub hills: Vec<Hill>,
    // Missing sculpt data reconstructs the default 65 × 65 zero grid on load.
    #[serde(skip_serializing_if = "untouched_sculpt")]
    pub sculpt: Vec<f32>,
}

/// Only omit the exact default grid; preserve invalid lengths and signed zeros.
fn untouched_sculpt(samples: &[f32]) -> bool {
    samples.len() == GRID_SIZE * GRID_SIZE && samples.iter().all(|v| v.to_bits() == 0)
}

impl Default for Terrain {
    fn default() -> Self {
        Self {
            visible: true,
            preview_grid: false,
            base: -0.95,
            roughness: 1.0,
            detail: TerrainDetail::Classic,
            frequency: 1.0,
            hills: vec![
                Hill::new("West Ridge", -7.5, 10.0, 5.2, 9.5, 6.1),
                Hill::new("East Ridge", 9.0, 17.0, 6.1, 10.0, 7.0),
                Hill::new("Far Summit", 0.4, 32.0, 10.0, 8.5, 7.8),
            ],
            sculpt: vec![0.0; GRID_SIZE * GRID_SIZE],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hill {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
}

impl Hill {
    pub fn new(name: &str, x: f32, z: f32, width: f32, depth: f32, height: f32) -> Self {
        Self {
            name: name.into(),
            x,
            z,
            width,
            depth,
            height,
        }
    }
}

impl Terrain {
    /// Conservative extrema, including sculpt edits and negative hills.
    pub(crate) fn height_bounds(&self) -> (f32, f32) {
        let relief = self.roughness.abs()
            * match self.detail {
                TerrainDetail::Classic => 0.485,
                _ => 2.0,
            };
        let low = self.base
            + self.hills.iter().map(|h| h.height.min(0.0)).sum::<f32>()
            + self.sculpt.iter().copied().fold(0.0_f32, f32::min)
            - relief
            - 0.001;
        let high = self.base
            + self.hills.iter().map(|h| h.height.max(0.0)).sum::<f32>()
            + self.sculpt.iter().copied().fold(0.0_f32, f32::max)
            + relief
            + 0.001;
        (low, high)
    }

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let hills = self
            .hills
            .iter()
            .map(|hill| {
                let dx = (x - hill.x) / hill.width;
                let dz = (z - hill.z) / hill.depth;
                (-dx * dx - dz * dz).exp() * hill.height
            })
            .sum::<f32>();
        let (fx, fz) = (x * self.frequency, z * self.frequency);
        let ridges = if self.roughness == 0.0 {
            0.0
        } else {
            self.detail.height(fx, fz)
        };
        self.base + hills + self.roughness * ridges + self.sculpt_at(x, z)
    }

    fn sculpt_at(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x - X_MIN, z - Z_MIN);
        if !(0.0..GRID_SPAN).contains(&x) || !(0.0..GRID_SPAN).contains(&z) {
            return 0.0;
        }
        let (ix, iz) = (x as usize, z as usize);
        let (fx, fz) = (x.fract(), z.fract());
        let index = iz * GRID_SIZE + ix;
        let near = self.sculpt[index] * (1.0 - fx) + self.sculpt[index + 1] * fx;
        let far =
            self.sculpt[index + GRID_SIZE] * (1.0 - fx) + self.sculpt[index + GRID_SIZE + 1] * fx;
        near * (1.0 - fz) + far * fz
    }

    pub fn brush(&mut self, x: f32, z: f32, radius: f32, strength: f32) {
        let (x, z) = (x - X_MIN, z - Z_MIN);
        let start = |v: f32| (v - radius).ceil().max(1.0) as usize;
        let end = |v: f32| (v + radius).floor().min(GRID_SPAN - 1.0) as usize;
        for iz in start(z)..=end(z) {
            for ix in start(x)..=end(x) {
                let falloff = (1.0 - (ix as f32 - x).hypot(iz as f32 - z) / radius).max(0.0);
                let sample = &mut self.sculpt[iz * GRID_SIZE + ix];
                *sample = (*sample + strength * falloff * falloff).clamp(-24.0, 24.0);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Water {
    pub visible: bool,
    pub level: f32,
    pub ripple: f32,
    /// Spatial frequency of the surface pattern.
    pub ripple_scale: f32,
    /// Stable seed so saved scenes reproduce the same water.
    pub ripple_seed: u32,
    pub reflection: f32,
    pub color: [f32; 3],
}

impl Default for Water {
    fn default() -> Self {
        Self {
            visible: true,
            level: 0.0,
            ripple: 1.0,
            ripple_scale: 1.0,
            ripple_seed: 0,
            reflection: 0.72,
            color: [0.06, 0.26, 0.30],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sky {
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_azimuth: f32,
    pub sun_elevation: f32,
    pub sun_glow: f32,
    pub haze: f32,
    pub clouds: f32,
    /// Stable seed for the procedural cloud pattern.
    pub cloud_seed: u32,
    /// Optional unoccluded diffuse sky lighting; zero preserves classic ambient fill.
    pub diffuse_fill: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            horizon: [0.85, 0.72, 0.61],
            zenith: [0.23, 0.47, 0.72],
            sun_color: [1.0, 0.83, 0.58],
            sun_azimuth: -29.0,
            sun_elevation: 17.0,
            sun_glow: 0.5,
            haze: 0.023,
            clouds: 0.15,
            cloud_seed: 0,
            diffuse_fill: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 2.8,
            z: -8.0,
            yaw: 0.0,
            pitch: -6.8,
            fov: 55.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Materials {
    pub grass: [f32; 3],
    pub stone: [f32; 3],
    pub sand: [f32; 3],
    pub rockiness: f32,
    pub beach_width: f32,
    pub ambient: f32,
    pub diffuse: f32,
}

impl Default for Materials {
    fn default() -> Self {
        Self {
            grass: [0.28, 0.39, 0.23],
            stone: [0.52, 0.44, 0.38],
            sand: [0.65, 0.53, 0.37],
            rockiness: 1.0,
            beach_width: 0.5,
            ambient: 0.46,
            diffuse: 0.60,
        }
    }
}

/// Export sampling quality. The interactive preview always uses one sample per pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Antialiasing {
    None,
    #[default]
    Regular,
    Fine,
}

/// Simple object-space patterns, inspired by Bryce's procedural material channels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TexturePattern {
    #[default]
    Solid,
    Checker,
    Marble,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Terrain,
    Sphere,
    Box,
    Disc,
    RectangularPrism,
    Pyramid,
    Cylinder,
    Cone,
    Decagon,
    Bean,
    Torus,
    Cusgon,
}

impl Shape {
    /// Stock primitives; generated terrain is created through the Terrain Lab.
    pub const ALL: [Self; 11] = [
        Self::Sphere,
        Self::Box,
        Self::Disc,
        Self::RectangularPrism,
        Self::Pyramid,
        Self::Cylinder,
        Self::Cone,
        Self::Decagon,
        Self::Bean,
        Self::Torus,
        Self::Cusgon,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "Generated terrain",
            Self::Sphere => "Sphere",
            Self::Box => "Box",
            Self::Disc => "Disc",
            Self::RectangularPrism => "Rectangular prism",
            Self::Pyramid => "Pyramid",
            Self::Cylinder => "Cylinder",
            Self::Cone => "Cone",
            Self::Decagon => "Decagon",
            Self::Bean => "Bean",
            Self::Torus => "Torus",
            Self::Cusgon => "Cusgon",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub name: String,
    pub shape: Shape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<TerrainRecipe>,
    #[serde(default = "default_cusgon_sides")]
    pub cusgon_sides: u8,
    /// Replace the torus's round tube with a rectangular, hollow-well profile.
    #[serde(default)]
    pub torus_square_profile: bool,
    pub visible: bool,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    #[serde(default)]
    pub rotation: [f32; 3],
    pub color: [f32; 3],
    #[serde(default)]
    pub material: ObjectMaterial,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjectMaterial {
    /// Embedded image color map; absent in legacy documents.
    pub image: Option<crate::image_material::ImageMaterial>,
    /// Multiplies the image color without changing its detail; white is neutral.
    pub image_tint: [f32; 3],
    pub mapping: crate::image_material::Mapping,
    pub normal_map: Option<crate::image_material::ImageMaterial>,
    pub roughness_map: Option<crate::image_material::ImageMaterial>,
    /// Displacement images are evaluated as bump relief, not geometry.
    pub height_map: Option<crate::image_material::ImageMaterial>,
    pub normal_strength: f32,
    pub height_strength: f32,
    pub normal_flip_green: bool,
    pub ambient: f32,
    /// None keeps ambient color linked to the object's diffuse color.
    pub ambient_color: Option<[f32; 3]>,
    pub diffuse: f32,
    pub specular: f32,
    pub specular_color: [f32; 3],
    pub shininess: f32,
    pub metallicity: f32,
    pub reflection: f32,
    pub transparency: f32,
    pub transparent_color: [f32; 3],
    /// Index of refraction: 1.0 is air and approximately 1.5 is glass.
    pub refraction: f32,
    pub pattern: TexturePattern,
    pub pattern_color: [f32; 3],
    pub pattern_scale: f32,
    /// Keep procedural texture coordinates attached to object scale.
    pub scale_with_object: bool,
    pub bump: f32,
}

impl Default for ObjectMaterial {
    fn default() -> Self {
        Self {
            image: None,
            image_tint: [1.0; 3],
            mapping: crate::image_material::Mapping::Planar,
            normal_map: None,
            roughness_map: None,
            height_map: None,
            normal_strength: 1.0,
            height_strength: 0.1,
            normal_flip_green: false,
            ambient: 0.35,
            ambient_color: None,
            diffuse: 0.65,
            specular: 0.3,
            specular_color: [1.0; 3],
            shininess: 32.0,
            metallicity: 0.0,
            reflection: 0.0,
            transparency: 0.0,
            transparent_color: [1.0; 3],
            refraction: 1.5,
            pattern: TexturePattern::Solid,
            pattern_color: [0.85, 0.85, 0.85],
            pattern_scale: 2.0,
            scale_with_object: true,
            bump: 0.0,
        }
    }
}

fn default_cusgon_sides() -> u8 {
    6
}

impl Object {
    pub fn new(shape: Shape, position: [f32; 3]) -> Self {
        Self {
            name: shape.label().into(),
            shape,
            terrain: (shape == Shape::Terrain).then(TerrainRecipe::default),
            cusgon_sides: default_cusgon_sides(),
            torus_square_profile: false,
            visible: true,
            position,
            scale: if shape == Shape::RectangularPrism {
                [1.5, 1.0, 0.6]
            } else {
                [1.0; 3]
            },
            rotation: [0.0; 3],
            color: [0.66, 0.48, 0.28],
            material: ObjectMaterial::default(),
        }
    }
}
