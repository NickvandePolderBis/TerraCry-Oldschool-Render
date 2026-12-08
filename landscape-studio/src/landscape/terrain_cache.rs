//! Terrain acceleration for preview rays and conservative ray bounds.
//!
//! A renderer lazily builds one height grid shared by its worker threads. Preview
//! intersection and shadow rays interpolate that grid; normals and exported rays
//! still evaluate the procedural surface directly. Samples outside the grid fall
//! back to the original surface, including distant reflected rays.
use crate::scene::Terrain;

pub(super) struct TerrainCache {
    x_min: f32,
    z_min: f32,
    heights: Vec<f32>,
}

const SPACING: f32 = 0.4;
const SIZE: usize = 551;

impl TerrainCache {
    pub(super) fn new(terrain: &Terrain, camera_x: f32, camera_z: f32) -> Self {
        let x_min = camera_x - 110.0;
        let z_min = camera_z - 110.0;
        let mut heights = Vec::with_capacity(SIZE * SIZE);
        for z in 0..SIZE {
            for x in 0..SIZE {
                heights.push(
                    terrain.height_at(x_min + x as f32 * SPACING, z_min + z as f32 * SPACING),
                );
            }
        }
        Self {
            x_min,
            z_min,
            heights,
        }
    }

    pub(super) fn height(&self, terrain: &Terrain, x: f32, z: f32) -> f32 {
        let x = (x - self.x_min) / SPACING;
        let z = (z - self.z_min) / SPACING;
        if !(0.0..(SIZE - 1) as f32).contains(&x) || !(0.0..(SIZE - 1) as f32).contains(&z) {
            return terrain.height_at(self.x_min + x * SPACING, self.z_min + z * SPACING);
        }
        let index = z as usize * SIZE + x as usize;
        let (fx, fz) = (x.fract(), z.fract());
        let near = self.heights[index] * (1.0 - fx) + self.heights[index + 1] * fx;
        let far = self.heights[index + SIZE] * (1.0 - fx) + self.heights[index + SIZE + 1] * fx;
        near * (1.0 - fz) + far * fz
    }
}
