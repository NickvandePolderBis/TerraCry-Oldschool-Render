//! Conservative terrain intervals for empty-space rejection on all ray types.
//!
//! Gaussian hills have analytic extrema over an X/Z rectangle. Procedural relief
//! and sculpt values contribute conservative global intervals. Preview rectangles
//! include the interpolation lattice's neighboring vertices. Bounds never replace
//! the actual terrain: candidate segments retain the existing fine marcher.
use super::{Renderer, Vec3};
use crate::scene::{Terrain, TerrainDetail};

pub(super) fn detail_bounds(terrain: &Terrain) -> (f32, f32) {
    let relief = terrain.roughness.abs()
        * match terrain.detail {
            TerrainDetail::Classic => 0.485,
            _ => 2.0,
        };
    (
        terrain.base - relief + terrain.sculpt.iter().copied().fold(0.0_f32, f32::min),
        terrain.base + relief + terrain.sculpt.iter().copied().fold(0.0_f32, f32::max),
    )
}

impl Renderer<'_> {
    fn terrain_rectangle_bounds(&self, a: Vec3, b: Vec3) -> (f32, f32) {
        let margin = if self.preview && self.smooth_terrain_slope.is_none() {
            0.4
        } else {
            0.0
        };
        let xmin = a.0.min(b.0) - margin;
        let xmax = a.0.max(b.0) + margin;
        let zmin = a.2.min(b.2) - margin;
        let zmax = a.2.max(b.2) + margin;
        let (mut low, mut high) = self.terrain_detail_bounds;
        for hill in &self.scene.terrain.hills {
            let dx = ((hill.x - hill.x.clamp(xmin, xmax)) / hill.width).abs();
            let dz = ((hill.z - hill.z.clamp(zmin, zmax)) / hill.depth).abs();
            let far_x = (hill.x - xmin).abs().max((hill.x - xmax).abs()) / hill.width;
            let far_z = (hill.z - zmin).abs().max((hill.z - zmax).abs()) / hill.depth;
            let maximum = (-dx * dx - dz * dz).exp() * hill.height;
            let minimum = (-far_x * far_x - far_z * far_z).exp() * hill.height;
            low += minimum.min(maximum);
            high += minimum.max(maximum);
        }
        (low - 0.001, high + 0.001)
    }

    pub(super) fn terrain_segment_empty(
        &self,
        origin: Vec3,
        ray: Vec3,
        start: f32,
        end: f32,
        above: bool,
    ) -> bool {
        let a = origin + ray * start;
        let b = origin + ray * end;
        let (low, high) = self.terrain_rectangle_bounds(a, b);
        if above {
            a.1.min(b.1) > high
        } else {
            a.1.max(b.1) < low
        }
    }
}

#[cfg(test)]
#[path = "../../Testing/unit/terrain_bounds.rs"]
mod tests;
