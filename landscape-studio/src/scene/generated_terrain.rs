//! Seeded, finite terrain objects inspired by Bryce's fractal terrain workflow.
//!
//! Version 1 generates a 129 × 129 diamond-square field, warps its sampling,
//! shapes mountain/hill/island footprints and optionally relaxes steep slopes.
//! Only the recipe is serialized; height samples and ray acceleration are rebuilt
//! by the renderer. Keep this algorithm stable for saved version 1 recipes.
//! This is an artistic heightfield, not a hydraulic/geological simulation.
use super::{Object, Shape};
use serde::{Deserialize, Serialize};

pub const TERRAIN_RESOLUTION: usize = 129;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Landform {
    #[default]
    Mountain,
    Hills,
    Islands,
}

impl Landform {
    pub const ALL: [Self; 3] = [Self::Mountain, Self::Hills, Self::Islands];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mountain => "Mountain",
            Self::Hills => "Rolling hills",
            Self::Islands => "Island group",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TerrainSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl TerrainSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small (8 units)",
            Self::Medium => "Medium (16 units)",
            Self::Large => "Large (32 units)",
        }
    }

    pub fn scale(self, kind: Landform) -> [f32; 3] {
        let half = match self {
            Self::Small => 4.0,
            Self::Medium => 8.0,
            Self::Large => 16.0,
        };
        let height = match kind {
            Landform::Mountain => 0.75,
            Landform::Hills => 0.28,
            Landform::Islands => 0.22,
        };
        [half, half * height, half]
    }
}

/// All geometry inputs are versioned and independent of world position/scale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerrainRecipe {
    pub version: u8,
    pub kind: Landform,
    pub seed: u32,
    pub roughness: f32,
    pub erosion: u8,
    pub layer_colors: bool,
    pub snowline: f32,
    pub rock_color: [f32; 3],
    pub snow_color: [f32; 3],
    pub shore_color: [f32; 3],
}

impl Default for TerrainRecipe {
    fn default() -> Self {
        Self {
            version: 1,
            kind: Landform::Mountain,
            seed: 1,
            roughness: 0.55,
            erosion: 4,
            layer_colors: true,
            snowline: 0.72,
            rock_color: [0.46, 0.42, 0.36],
            snow_color: [0.9, 0.92, 0.94],
            shore_color: [0.68, 0.59, 0.43],
        }
    }
}

impl TerrainRecipe {
    /// Reuse unchanged heights across wireframe redraws and renderer instances.
    pub(crate) fn cached_heightfield(&self) -> std::sync::Arc<HeightField> {
        static CACHE: crate::terrain_geometry_cache::TerrainGeometryCache<HeightField> =
            crate::terrain_geometry_cache::TerrainGeometryCache::new();
        CACHE.get(self, || self.generate())
    }

    pub fn valid(&self) -> bool {
        self.version == 1
            && (0.0..=1.0).contains(&self.roughness)
            && self.erosion <= 12
            && (0.2..=1.0).contains(&self.snowline)
            && [self.rock_color, self.snow_color, self.shore_color]
                .into_iter()
                .flatten()
                .all(|v| (0.0..=1.0).contains(&v))
    }

    /// Create an ordinary transformable object with access to every material map.
    pub fn object(&self, size: TerrainSize, position: [f32; 3]) -> Object {
        let mut object = Object::new(Shape::Terrain, position);
        object.name = format!("{} {}", self.kind.label(), self.seed);
        object.scale = size.scale(self.kind);
        object.color = [0.27, 0.37, 0.19];
        object.material.specular = 0.08;
        object.material.mapping = crate::image_material::Mapping::Triplanar;
        object.terrain = Some(self.clone());
        object
    }

    /// Generate normalized heights, tapering to zero at every boundary vertex.
    pub fn generate(&self) -> HeightField {
        let n = TERRAIN_RESOLUTION;
        let raw = diamond_square(self.seed, self.roughness);
        let warp = diamond_square(self.seed ^ 0xa53c_9e17, 0.45);
        let mut rng = Random(self.seed ^ 0x71d2_0b43);
        let centers: Vec<_> = (0..7)
            .map(|i| {
                // Jitter a ring rather than placing all islands in one central blob.
                let angle = i as f32 * std::f32::consts::TAU / 7.0 + rng.unit() * 0.4;
                let radius = if i == 0 {
                    0.12
                } else {
                    0.47 + rng.unit() * 0.16
                };
                (
                    angle.cos() * radius,
                    angle.sin() * radius,
                    0.19 + rng.unit() * 0.11,
                    0.75 + rng.unit() * 0.5,
                    rng.unit() * std::f32::consts::TAU,
                    0.65 + rng.unit() * 0.35,
                )
            })
            .collect();
        let mut samples = vec![0.0; n * n];
        for z in 1..n - 1 {
            for x in 1..n - 1 {
                let px = 2.0 * x as f32 / (n - 1) as f32 - 1.0;
                let pz = 2.0 * z as f32 / (n - 1) as f32 - 1.0;
                let wx = px + (warp.sample(px, pz) - 0.5) * 0.22;
                let wz = pz + (warp.sample(-pz, px) - 0.5) * 0.22;
                let noise = raw.sample(wx, wz);
                let edge = smooth((1.0 - px.abs().max(pz.abs())) / 0.16);
                let h = match self.kind {
                    Landform::Mountain => {
                        let radius = (wx * wx * 0.85 + wz * wz * 1.15).sqrt();
                        let mask = (1.0 - radius).max(0.0);
                        mask * (0.28 + noise * 0.95)
                    }
                    Landform::Hills | Landform::Islands => {
                        let broadening = if self.kind == Landform::Hills {
                            1.85
                        } else {
                            1.0
                        };
                        let mask = centers
                            .iter()
                            .map(|&(cx, cz, r, stretch, angle, elevation)| {
                                let (sin, cos) = angle.sin_cos();
                                let dx = ((wx - cx) * cos + (wz - cz) * sin) / stretch;
                                let dz = (-(wx - cx) * sin + (wz - cz) * cos) * stretch;
                                let local_noise =
                                    raw.sample(dx / (r * broadening), dz / (r * broadening));
                                let coast = 1.0 + (local_noise - 0.5) * 0.7;
                                let distance =
                                    (dx * dx + dz * dz).sqrt() / (r * broadening * coast);
                                smooth(1.0 - distance) * elevation * (0.2 + local_noise * 1.3)
                            })
                            .fold(0.0_f32, f32::max);
                        mask * (0.40 + noise * 0.8)
                    }
                };
                samples[z * n + x] = h * edge;
            }
        }
        normalize(&mut samples);
        // Simultaneous downhill transfers avoid scan-direction erosion bias.
        relax(&mut samples, self.erosion);
        normalize(&mut samples);
        HeightField { samples }
    }
}

/// In-memory normalized grid. Triangle interpolation matches the ray tracer.
pub struct HeightField {
    pub samples: Vec<f32>,
}

impl HeightField {
    pub fn at(&self, x: usize, z: usize) -> f32 {
        self.samples[z * TERRAIN_RESOLUTION + x]
    }

    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let end = TERRAIN_RESOLUTION - 1;
        let u = ((x + 1.0) * 0.5 * end as f32).clamp(0.0, end as f32);
        let v = ((z + 1.0) * 0.5 * end as f32).clamp(0.0, end as f32);
        let ix = (u as usize).min(end - 1);
        let iz = (v as usize).min(end - 1);
        let (fx, fz) = (u - ix as f32, v - iz as f32);
        let a = self.at(ix, iz);
        let b = self.at(ix + 1, iz);
        let c = self.at(ix, iz + 1);
        let d = self.at(ix + 1, iz + 1);
        if fx + fz <= 1.0 {
            a + (b - a) * fx + (c - a) * fz
        } else {
            d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz)
        }
    }
}

/// Fixed integer PRNG: no clock, platform RNG or new dependency affects a seed.
struct Random(u32);
impl Random {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut v = self.0;
        v = (v ^ (v >> 16)).wrapping_mul(0x21f0_aaad);
        v = (v ^ (v >> 15)).wrapping_mul(0x735a_2d97);
        ((v ^ (v >> 15)) >> 8) as f32 / 16_777_215.0
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn normalize(samples: &mut [f32]) {
    let high = samples.iter().copied().fold(0.0_f32, f32::max).max(1e-8);
    for v in samples {
        *v = (*v / high).clamp(0.0, 1.0);
    }
}

fn diamond_square(seed: u32, roughness: f32) -> HeightField {
    let n = TERRAIN_RESOLUTION;
    let mut samples = vec![0.0; n * n];
    let mut rng = Random(seed);
    for index in [0, n - 1, n * (n - 1), n * n - 1] {
        samples[index] = rng.unit();
    }
    let mut step = n - 1;
    let mut amplitude = 0.65;
    while step > 1 {
        let half = step / 2;
        for z in (half..n - 1).step_by(step) {
            for x in (half..n - 1).step_by(step) {
                samples[z * n + x] = (samples[(z - half) * n + x - half]
                    + samples[(z - half) * n + x + half]
                    + samples[(z + half) * n + x - half]
                    + samples[(z + half) * n + x + half])
                    * 0.25
                    + (rng.unit() * 2.0 - 1.0) * amplitude;
            }
        }
        for z in (0..n).step_by(half) {
            for x in (((z / half + 1) % 2) * half..n).step_by(step) {
                let mut sum = 0.0;
                let mut count = 0.0;
                for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let xx = x as isize + dx * half as isize;
                    let zz = z as isize + dz * half as isize;
                    if xx >= 0 && zz >= 0 && xx < n as isize && zz < n as isize {
                        sum += samples[zz as usize * n + xx as usize];
                        count += 1.0;
                    }
                }
                samples[z * n + x] = sum / count + (rng.unit() * 2.0 - 1.0) * amplitude;
            }
        }
        amplitude *= 0.35 + roughness * 0.4;
        step = half;
    }
    let low = samples.iter().copied().fold(f32::INFINITY, f32::min);
    for v in &mut samples {
        *v -= low;
    }
    normalize(&mut samples);
    HeightField { samples }
}

/// Bounded thermal relaxation moves material to steep downhill interior neighbors.
fn relax(samples: &mut [f32], passes: u8) {
    let n = TERRAIN_RESOLUTION;
    let mut changes = vec![0.0; n * n];
    for _ in 0..passes {
        changes.fill(0.0);
        for z in 1..n - 1 {
            for x in 1..n - 1 {
                let index = z * n + x;
                let mut drops = [(index, 0.0); 4];
                let mut total = 0.0;
                let mut largest = 0.0_f32;
                for (slot, (dx, dz)) in drops.iter_mut().zip([(-1, 0), (1, 0), (0, -1), (0, 1)]) {
                    let xx = (x as isize + dx) as usize;
                    let zz = (z as isize + dz) as usize;
                    if xx > 0 && zz > 0 && xx < n - 1 && zz < n - 1 {
                        let neighbor = zz * n + xx;
                        let drop = (samples[index] - samples[neighbor] - 0.018).max(0.0);
                        *slot = (neighbor, drop);
                        total += drop;
                        largest = largest.max(drop);
                    }
                }
                if total > 0.0 {
                    let transfer = largest * 0.22;
                    changes[index] -= transfer;
                    for (neighbor, drop) in drops {
                        changes[neighbor] += transfer * drop / total;
                    }
                }
            }
        }
        for (height, change) in samples.iter_mut().zip(&changes) {
            *height += change;
        }
    }
}

#[cfg(test)]
#[path = "../../Testing/unit/generated_terrain.rs"]
mod tests;
