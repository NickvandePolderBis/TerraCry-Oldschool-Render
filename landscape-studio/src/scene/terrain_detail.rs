//! Deterministic terrain relief for classic waves, rocky mountains and dunes.
//!
//! Old scenes default to Classic to retain their appearance. New scene templates
//! select Mountains or Dunes explicitly. All profiles stay inside ±2 height units
//! before roughness scaling so the renderer can safely reject rays above terrain.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TerrainDetail {
    #[default]
    Classic,
    Mountains,
    Dunes,
}

impl TerrainDetail {
    pub const ALL: [Self; 3] = [Self::Classic, Self::Mountains, Self::Dunes];

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic waves",
            Self::Mountains => "Rocky mountains",
            Self::Dunes => "Wind-shaped dunes",
        }
    }

    pub(super) fn height(self, x: f32, z: f32) -> f32 {
        match self {
            Self::Classic => {
                (x * 1.17 + z * 0.48).sin() * 0.32
                    + (x * 2.8 - z * 1.6).cos() * 0.12
                    + (x * 5.1 + z * 4.3).sin() * 0.045
            }
            Self::Mountains => {
                // Irregular ridges at multiple scales, without repeating bands.
                let warp = noise(x * 0.11, z * 0.11) * 2.0;
                let mut detail = 0.0;
                let mut frequency = 0.35;
                let mut amplitude = 0.9;
                for _ in 0..4 {
                    let n = noise((x + warp) * frequency, (z - warp) * frequency);
                    detail += (1.0 - n.abs() * 2.0) * amplitude;
                    frequency *= 2.1;
                    amplitude *= 0.46;
                }
                detail
            }
            Self::Dunes => {
                // Broad crests with gently wandering direction, separate from
                // the fine wind ripples used for shading in surface_detail().
                let warp = noise(x * 0.13, z * 0.13) * 1.8;
                (x * 0.65 + z * 0.22 + warp).sin() * 0.65 + noise(x * 0.28 + 9.0, z * 0.28) * 0.2
            }
        }
    }

    /// Small-scale surface relief used for shading, not silhouette geometry.
    pub(crate) fn surface_detail(self, x: f32, z: f32) -> f32 {
        match self {
            Self::Dunes => {
                let warp = noise(x * 0.3, z * 0.3);
                (x * 9.0 + z * 2.5 + warp * 3.0).sin() * 0.012
            }
            _ => 0.0,
        }
    }
}

/// Smooth deterministic noise in [-1, 1], using integer hashes instead of trig.
fn noise(x: f32, z: f32) -> f32 {
    let lattice = |x: i32, z: i32| {
        let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb_352d);
        h ^= h >> 15;
        (h >> 8) as f32 / 8_388_607.5 - 1.0
    };
    let (ix, iz) = (x.floor() as i32, z.floor() as i32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fz) = (smooth(x - x.floor()), smooth(z - z.floor()));
    let a = lattice(ix, iz) * (1.0 - fx) + lattice(ix + 1, iz) * fx;
    let b = lattice(ix, iz + 1) * (1.0 - fx) + lattice(ix + 1, iz + 1) * fx;
    a * (1.0 - fz) + b * fz
}
