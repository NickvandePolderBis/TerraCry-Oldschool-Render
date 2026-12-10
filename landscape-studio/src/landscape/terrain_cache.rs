//! World-anchored, lazy terrain tiles for preview intersections and shading.
//!
//! Worker threads share tiles initialized only when a ray visits them. Integer
//! world-grid coordinates keep the surface identical while the camera moves.
//! Outside the cache window the same interpolation is evaluated directly, so
//! reflected rays and window boundaries cannot switch to a different surface.
use crate::scene::Terrain;
use std::sync::OnceLock;

pub(super) struct TerrainCache {
    tile_x: i32,
    tile_z: i32,
    tiles: Vec<OnceLock<Vec<f32>>>,
}

const SPACING: f32 = 0.4;
const CELLS: i32 = 32;
const SIDE: usize = CELLS as usize + 1;
const TILES: i32 = 67;

impl TerrainCache {
    pub(super) fn new(_terrain: &Terrain, camera_x: f32, camera_z: f32) -> Self {
        Self {
            tile_x: (camera_x / SPACING).floor() as i32 / CELLS - TILES / 2,
            tile_z: (camera_z / SPACING).floor() as i32 / CELLS - TILES / 2,
            tiles: (0..TILES * TILES).map(|_| OnceLock::new()).collect(),
        }
    }

    pub(super) fn height(&self, terrain: &Terrain, x: f32, z: f32) -> f32 {
        let (x, z) = (x / SPACING, z / SPACING);
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        let (tx, tz) = (ix.div_euclid(CELLS), iz.div_euclid(CELLS));
        let (cx, cz) = (tx - self.tile_x, tz - self.tile_z);
        let sample = |x: i32, z: i32| terrain.height_at(x as f32 * SPACING, z as f32 * SPACING);
        let [a, b, c, d] = if (0..TILES).contains(&cx) && (0..TILES).contains(&cz) {
            let heights = self.tiles[(cz * TILES + cx) as usize].get_or_init(|| {
                let mut heights = Vec::with_capacity(SIDE * SIDE);
                for z in 0..=CELLS {
                    for x in 0..=CELLS {
                        heights.push(sample(tx * CELLS + x, tz * CELLS + z));
                    }
                }
                heights
            });
            let index = iz.rem_euclid(CELLS) as usize * SIDE + ix.rem_euclid(CELLS) as usize;
            [
                heights[index],
                heights[index + 1],
                heights[index + SIDE],
                heights[index + SIDE + 1],
            ]
        } else {
            [
                sample(ix, iz),
                sample(ix + 1, iz),
                sample(ix, iz + 1),
                sample(ix + 1, iz + 1),
            ]
        };
        let (fx, fz) = (x - x.floor(), z - z.floor());
        let near = a * (1.0 - fx) + b * fx;
        let far = c * (1.0 - fx) + d * fx;
        near * (1.0 - fz) + far * fz
    }
}
