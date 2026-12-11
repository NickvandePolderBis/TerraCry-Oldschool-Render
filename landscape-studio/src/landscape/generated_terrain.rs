//! Exact ray intersections for finite generated heightfields.
//!
//! A min/max quadtree rejects empty cells before intersecting their two triangles.
//! Preview, export, picking, reflections and shadows all use the same mesh and
//! interpolated vertex normals. Local X/Z span [-1, 1], heights span [0, 1],
//! and a flat underside closes the zero-edged mesh. World transforms preserve
//! the ray parameter, including nonuniform scales and rotated terrain objects.
use super::{ObjectTransform, Vec3};
use crate::scene::{HeightField, TERRAIN_RESOLUTION, TerrainRecipe};

struct Node {
    x: usize,
    z: usize,
    span: usize,
    low: f32,
    high: f32,
    children: Option<[usize; 4]>,
}

pub(super) struct TerrainMesh {
    field: std::sync::Arc<HeightField>,
    normals: Vec<Vec3>,
    nodes: Vec<Node>,
}

impl TerrainMesh {
    /// Retain the exact mesh, normals and quadtree across camera/material edits.
    pub(super) fn cached(recipe: &TerrainRecipe) -> std::sync::Arc<Self> {
        static CACHE: crate::terrain_geometry_cache::TerrainGeometryCache<TerrainMesh> =
            crate::terrain_geometry_cache::TerrainGeometryCache::new();
        CACHE.get(recipe, || Self::new(recipe))
    }

    pub(super) fn new(recipe: &TerrainRecipe) -> Self {
        let field = recipe.cached_heightfield();
        let n = TERRAIN_RESOLUTION;
        let step = 2.0 / (n - 1) as f32;
        let mut normals = Vec::with_capacity(n * n);
        for z in 0..n {
            for x in 0..n {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(n - 1));
                let (back, front) = (z.saturating_sub(1), (z + 1).min(n - 1));
                normals.push(
                    Vec3(
                        (field.at(left, z) - field.at(right, z)) / ((right - left) as f32 * step),
                        1.0,
                        (field.at(x, back) - field.at(x, front)) / ((front - back) as f32 * step),
                    )
                    .normalized(),
                );
            }
        }
        let mut mesh = Self {
            field,
            normals,
            nodes: Vec::new(),
        };
        mesh.build_node(0, 0, n - 1);
        mesh
    }

    fn build_node(&mut self, x: usize, z: usize, span: usize) -> usize {
        let index = self.nodes.len();
        self.nodes.push(Node {
            x,
            z,
            span,
            low: 0.0,
            high: 0.0,
            children: None,
        });
        let (low, high, children) = if span == 1 {
            let values = [
                self.field.at(x, z),
                self.field.at(x + 1, z),
                self.field.at(x, z + 1),
                self.field.at(x + 1, z + 1),
            ];
            (
                values.into_iter().fold(f32::INFINITY, f32::min),
                values.into_iter().fold(f32::NEG_INFINITY, f32::max),
                None,
            )
        } else {
            let half = span / 2;
            let children = [(x, z), (x + half, z), (x, z + half), (x + half, z + half)]
                .map(|(x, z)| self.build_node(x, z, half));
            let low = children
                .iter()
                .map(|&i| self.nodes[i].low)
                .fold(f32::INFINITY, f32::min);
            let high = children
                .iter()
                .map(|&i| self.nodes[i].high)
                .fold(f32::NEG_INFINITY, f32::max);
            (low, high, Some(children))
        };
        self.nodes[index].low = low;
        self.nodes[index].high = high;
        self.nodes[index].children = children;
        index
    }

    pub(super) fn intersect(
        &self,
        transform: ObjectTransform,
        origin: Vec3,
        ray: Vec3,
        limit: f32,
    ) -> Option<(f32, Vec3)> {
        let origin = transform.local_direction(origin - transform.center);
        let ray = transform.local_direction(ray);
        let mut hit = None;
        let mut nearest = limit;
        if ray.1.abs() > 1e-10 {
            let distance = -origin.1 / ray.1;
            let p = origin + ray * distance;
            if distance > 0.001
                && distance < nearest
                && p.0.abs() <= 1.0
                && p.2.abs() <= 1.0
                && self.field.sample(p.0, p.2) > 0.0
            {
                nearest = distance;
                hit = Some((distance, Vec3(0.0, -1.0, 0.0)));
            }
        }
        self.visit(0, origin, ray, &mut nearest, &mut hit);
        hit.map(|(t, n)| (t, transform.rotate(n.unscale(transform.scale)).normalized()))
    }

    fn node_entry(&self, index: usize, origin: Vec3, ray: Vec3, limit: f32) -> Option<f32> {
        let node = &self.nodes[index];
        if node.high == 0.0 {
            return None;
        }
        let step = 2.0 / (TERRAIN_RESOLUTION - 1) as f32;
        let low = Vec3(
            -1.0 + node.x as f32 * step,
            node.low - 1e-6,
            -1.0 + node.z as f32 * step,
        );
        let high = Vec3(
            low.0 + node.span as f32 * step,
            node.high + 1e-6,
            low.2 + node.span as f32 * step,
        );
        let mut near = 0.001_f32;
        let mut far = limit;
        for ((o, d), (lo, hi)) in origin
            .components()
            .into_iter()
            .zip(ray.components())
            .zip(low.components().into_iter().zip(high.components()))
        {
            if d.abs() < 1e-10 {
                if o < lo || o > hi {
                    return None;
                }
            } else {
                let (a, b) = ((lo - o) / d, (hi - o) / d);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
                if near > far {
                    return None;
                }
            }
        }
        Some(near)
    }

    fn visit(
        &self,
        index: usize,
        origin: Vec3,
        ray: Vec3,
        nearest: &mut f32,
        hit: &mut Option<(f32, Vec3)>,
    ) {
        if self.node_entry(index, origin, ray, *nearest).is_none() {
            return;
        }
        let node = &self.nodes[index];
        if let Some(children) = node.children {
            let mut candidates = children.map(|i| {
                (
                    self.node_entry(i, origin, ray, *nearest)
                        .unwrap_or(f32::INFINITY),
                    i,
                )
            });
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (entry, child) in candidates {
                if entry <= *nearest {
                    self.visit(child, origin, ray, nearest, hit);
                }
            }
        } else {
            self.cell_hit(node.x, node.z, origin, ray, nearest, hit);
        }
    }

    fn cell_hit(
        &self,
        x: usize,
        z: usize,
        origin: Vec3,
        ray: Vec3,
        nearest: &mut f32,
        hit: &mut Option<(f32, Vec3)>,
    ) {
        let n = TERRAIN_RESOLUTION;
        let step = 2.0 / (n - 1) as f32;
        let (x0, z0) = (-1.0 + x as f32 * step, -1.0 + z as f32 * step);
        let (a, b, c, d) = (
            self.field.at(x, z),
            self.field.at(x + 1, z),
            self.field.at(x, z + 1),
            self.field.at(x + 1, z + 1),
        );
        if a.max(b).max(c).max(d) == 0.0 {
            return;
        }
        for (second, base, sx, sz) in [
            (false, a, (b - a) / step, (c - a) / step),
            (true, b + c - d, (d - c) / step, (d - b) / step),
        ] {
            // Zero-height exterior is empty, not a rectangular ground tile.
            if (!second && a.max(b).max(c) == 0.0) || (second && b.max(c).max(d) == 0.0) {
                continue;
            }
            let denominator = ray.1 - sx * ray.0 - sz * ray.2;
            if denominator.abs() < 1e-10 {
                continue;
            }
            let t = (base + sx * (origin.0 - x0) + sz * (origin.2 - z0) - origin.1) / denominator;
            if t <= 0.001 || t > *nearest {
                continue;
            }
            let p = origin + ray * t;
            let (u, v) = ((p.0 - x0) / step, (p.2 - z0) / step);
            let tolerance = 1e-4;
            if u < -tolerance
                || v < -tolerance
                || u > 1.0 + tolerance
                || v > 1.0 + tolerance
                || (!second && u + v > 1.0 + tolerance)
                || (second && u + v < 1.0 - tolerance)
            {
                continue;
            }
            let normal = if second {
                self.normals[(z + 1) * n + x + 1] * (u + v - 1.0)
                    + self.normals[(z + 1) * n + x] * (1.0 - u)
                    + self.normals[z * n + x + 1] * (1.0 - v)
            } else {
                self.normals[z * n + x] * (1.0 - u - v)
                    + self.normals[z * n + x + 1] * u
                    + self.normals[(z + 1) * n + x] * v
            };
            *nearest = t;
            *hit = Some((t, normal.normalized()));
        }
    }
}

/// Height/slope colors retain classic ambient/diffuse/specular material shading.
pub(super) fn layer_color(
    recipe: &TerrainRecipe,
    base: Vec3,
    local: Vec3,
    slope: f32,
    shore_height: Option<f32>,
) -> Vec3 {
    use super::smoothstep;
    let rock = smoothstep(0.15, 0.65, 1.0 - slope);
    let mut color = base.mix(recipe.rock_color.into(), rock);
    if recipe.kind == crate::scene::Landform::Mountain {
        let snow = smoothstep(recipe.snowline - 0.08, recipe.snowline + 0.08, local.1)
            * smoothstep(0.3, 0.8, slope);
        color = color.mix(recipe.snow_color.into(), snow);
    }
    if let Some(height) = shore_height {
        color = Vec3::from(recipe.shore_color).mix(color, smoothstep(0.0, 0.08, height));
    }
    color
}

#[cfg(test)]
#[path = "../../Testing/unit/generated_terrain_render.rs"]
mod tests;
