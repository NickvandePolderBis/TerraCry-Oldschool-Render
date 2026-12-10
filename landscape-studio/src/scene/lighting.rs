//! Editable radial lights for classic direct illumination.
//!
//! Light intensity is an artistic multiplier at one scene unit, not lumens.
//! A small falloff floor keeps a point source finite near its center; it does
//! not turn the source into an area light or soften its shadows. Old scenes
//! have no local lights, preserving their existing composition and workflow.
use serde::{Deserialize, Serialize};

pub const MAX_LIGHTS: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointLight {
    pub enabled: bool,
    pub position: [f32; 3],
    pub color: [f32; 3],
    /// Relative strength, with inverse-square falloff beyond `falloff_radius`.
    pub intensity: f32,
    /// Minimum distance used for attenuation, in scene units.
    pub falloff_radius: f32,
    pub casts_shadows: bool,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            enabled: true,
            position: [0.0, 5.0, 0.0],
            color: [1.0, 0.82, 0.62],
            intensity: 30.0,
            falloff_radius: 1.0,
            casts_shadows: true,
        }
    }
}

impl PointLight {
    /// Validate even disabled lights so enabling them cannot introduce NaNs.
    pub(super) fn valid(&self) -> bool {
        self.position.iter().all(|v| (-100.0..=100.0).contains(v))
            && self.color.iter().all(|v| (0.0..=1.0).contains(v))
            && (0.0..=1000.0).contains(&self.intensity)
            && (0.1..=10.0).contains(&self.falloff_radius)
    }
}
