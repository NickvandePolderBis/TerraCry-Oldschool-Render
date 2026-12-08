//! CPU ray tracer for terrain, objects, atmosphere and reflective water.
//! Preview uses reduced sampling; export supports adaptive or full antialiasing.
mod cylinder;
mod terrain_cache;
use std::sync::OnceLock;
use terrain_cache::TerrainCache;

use crate::scene::{Antialiasing, Camera, Object, ObjectMaterial, Scene, Shape, TexturePattern};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
pub struct Vec3(pub f32, pub f32, pub f32);

impl From<[f32; 3]> for Vec3 {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Self(x, y, z)
    }
}

impl Vec3 {
    fn dot(self, other: Self) -> f32 {
        self.0 * other.0 + self.1 * other.1 + self.2 * other.2
    }

    fn normalized(self) -> Self {
        self * self.dot(self).sqrt().recip()
    }

    fn mix(self, other: Self, amount: f32) -> Self {
        self * (1.0 - amount) + other * amount
    }

    fn tint(self, other: Self) -> Self {
        Self(self.0 * other.0, self.1 * other.1, self.2 * other.2)
    }

    fn components(self) -> [f32; 3] {
        [self.0, self.1, self.2]
    }

    fn unscale(self, scale: Vec3) -> Self {
        Self(self.0 / scale.0, self.1 / scale.1, self.2 / scale.2)
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0, self.1 + other.1, self.2 + other.2)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;

    fn mul(self, scale: f32) -> Self {
        Self(self.0 * scale, self.1 * scale, self.2 * scale)
    }
}

pub struct View {
    origin: Vec3,
    forward: Vec3,
    up: Vec3,
    right: Vec3,
    scale: f32,
}

impl View {
    pub fn new(camera: Camera) -> Self {
        let (sy, cy) = camera.yaw.to_radians().sin_cos();
        let (sp, cp) = camera.pitch.to_radians().sin_cos();
        Self {
            origin: Vec3(camera.x, camera.y, camera.z),
            forward: Vec3(sy * cp, sp, cy * cp),
            up: Vec3(-sy * sp, cp, -cy * sp),
            right: Vec3(cy, 0.0, -sy),
            scale: (camera.fov.to_radians() * 0.5).tan(),
        }
    }

    fn ray(&self, x: f32, y: f32, width: u32, height: u32) -> Vec3 {
        let scale = (height as f32).recip();
        let x = (2.0 * x - width as f32) * scale;
        let y = (height as f32 - 2.0 * y) * scale;
        self.screen_ray([x, y])
    }

    fn screen_ray(&self, [x, y]: [f32; 2]) -> Vec3 {
        (self.forward + self.right * (x * self.scale) + self.up * (y * self.scale)).normalized()
    }

    pub fn project_line(&self, mut a: Vec3, mut b: Vec3) -> Option<[[f32; 2]; 2]> {
        const NEAR: f32 = 0.2;
        a = a - self.origin;
        b = b - self.origin;
        let (az, bz) = (a.dot(self.forward), b.dot(self.forward));
        if az < NEAR && bz < NEAR {
            return None;
        }
        if az < NEAR {
            a = a.mix(b, (NEAR - az) / (bz - az));
        } else if bz < NEAR {
            b = b.mix(a, (NEAR - bz) / (az - bz));
        }
        Some([a, b].map(|p| {
            let depth = p.dot(self.forward) * self.scale;
            [p.dot(self.right) / depth, p.dot(self.up) / depth]
        }))
    }
}

pub struct Renderer<'a> {
    scene: &'a Scene,
    terrain_cache: OnceLock<TerrainCache>,
    terrain_bounds: (f32, f32),
    view: View,
    sun: Vec3,
    step: f32,
    preview_grid: bool,
    preview: bool,
    objects: Vec<(usize, Shape, ObjectTransform)>,
}

impl<'a> Renderer<'a> {
    pub fn new(scene: &'a Scene, preview: bool) -> Self {
        let (sa, ca) = scene.sky.sun_azimuth.to_radians().sin_cos();
        let (se, ce) = scene.sky.sun_elevation.to_radians().sin_cos();
        Self {
            scene,
            terrain_cache: OnceLock::new(),
            terrain_bounds: scene.terrain.height_bounds(),
            view: View::new(scene.camera),
            sun: Vec3(sa * ce, se, ca * ce),
            step: if preview { 0.48 } else { 0.18 },
            preview_grid: preview && scene.terrain.preview_grid,
            preview,
            objects: scene
                .objects
                .iter()
                .enumerate()
                .filter(|(_, object)| object.visible)
                .map(|(index, object)| (index, object.shape, ObjectTransform::new(object)))
                .collect(),
        }
    }

    /// Render a fast center-sampled image, then supersample selected export pixels.
    /// Regular detects contrast in the first pass; Fine samples every pixel.
    pub fn rgb(&self, width: u32, height: u32) -> Vec<u8> {
        let mut pixels = self.render_pass(width, height, |x, y| {
            self.sample_pixel(x, y, width, height, 1)
        });
        if self.preview || self.scene.antialiasing == Antialiasing::None {
            self.scene.render_style.apply(&mut pixels, width);
            return pixels;
        }
        let base = &pixels;
        pixels = self.render_pass(width, height, |x, y| {
            let index = ((y * width + x) * 3) as usize;
            match self.scene.antialiasing {
                Antialiasing::None => unreachable!(),
                Antialiasing::Regular if !high_contrast(base, width, height, x, y) => {
                    [base[index], base[index + 1], base[index + 2]]
                }
                Antialiasing::Regular => self.sample_pixel(x, y, width, height, 2),
                Antialiasing::Fine => self.sample_pixel(x, y, width, height, 3),
            }
        });
        self.scene.render_style.apply(&mut pixels, width);
        pixels
    }

    fn render_pass(
        &self,
        width: u32,
        height: u32,
        pixel: impl Fn(u32, u32) -> [u8; 3] + Sync,
    ) -> Vec<u8> {
        if width == 0 || height == 0 {
            return Vec::new();
        }
        let row_bytes = width as usize * 3;
        let mut pixels = vec![0; row_bytes * height as usize];
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        let rows_per_worker = (height as usize).div_ceil(workers);
        std::thread::scope(|scope| {
            let pixel = &pixel;
            for (chunk, rows) in pixels.chunks_mut(rows_per_worker * row_bytes).enumerate() {
                scope.spawn(move || {
                    for (row, buffer) in rows.chunks_mut(row_bytes).enumerate() {
                        let y = (chunk * rows_per_worker + row) as u32;
                        for (x, output) in buffer.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                            *output = pixel(x as u32, y);
                        }
                    }
                });
            }
        });
        pixels
    }

    fn sample_pixel(&self, x: u32, y: u32, width: u32, height: u32, grid: u32) -> [u8; 3] {
        let mut color = Vec3(0.0, 0.0, 0.0);
        for sy in 0..grid {
            for sx in 0..grid {
                let ray = self.view.ray(
                    x as f32 + (sx as f32 + 0.5) / grid as f32,
                    y as f32 + (sy as f32 + 0.5) / grid as f32,
                    width,
                    height,
                );
                color = color + self.trace(self.view.origin, ray, 0, height);
            }
        }
        (color * (1.0 / (grid * grid) as f32))
            .components()
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// Follow reflected and transmitted rays with a fixed recursion bound.
    fn trace(&self, origin: Vec3, ray: Vec3, depth: u8, height: u32) -> Vec3 {
        const BIAS: f32 = 0.004;
        if depth >= self.scene.ray_depth {
            return self.sky(ray);
        }
        let water = self.water_distance(origin, ray);
        let limit = water.min(105.0);
        let object = self.closest_object(origin, ray, limit);
        let distance = object.map_or(limit, |(_, distance, _)| distance);

        if let Some(hit) = self.terrain_hit(origin, ray, distance) {
            let point = origin + ray * hit;
            let mut ground = self.ground(point);
            if self.preview_grid && depth == 0 {
                let footprint = 2.0 * self.view.scale * hit / height as f32;
                ground = ground.mix(
                    Vec3(0.30, 0.36, 0.39),
                    grid_opacity(point, hit, footprint, ray.1.abs()),
                );
            }
            self.haze(ground, hit)
        } else if let Some((index, distance, outward_normal)) = object {
            let point = origin + ray * distance;
            let object = &self.scene.objects[index];
            let material = &object.material;
            let transform = ObjectTransform::new(object);
            let local = transform.texture_point(point, material.scale_with_object);
            let texture = texture_value(material, local);
            let projections = image_projections(material, transform, local, outward_normal);
            let base = if let Some(image) = &material.image {
                sample_projections(image, &projections)
            } else {
                Vec3::from(object.color).mix(material.pattern_color.into(), texture)
            };
            let normal = bump_normal(material, transform, point, outward_normal);
            let normal = mapped_normal(material, &projections, normal);
            let shininess = material
                .roughness_map
                .as_ref()
                .map_or(material.shininess, |map| {
                    let roughness = sample_projections(map, &projections).0.clamp(0.04, 1.0);
                    (2.0 / roughness.powi(4) - 2.0).clamp(1.0, 256.0)
                });
            let entering = ray.dot(outward_normal) < 0.0;
            let facing = if entering { normal } else { normal * -1.0 };
            let direct = normal.dot(self.sun).max(0.0) * self.light_visibility(point, normal);
            let reflected_light = normal * (2.0 * normal.dot(self.sun)) - self.sun;
            let highlight = reflected_light.dot(ray * -1.0).max(0.0).powf(shininess)
                * material.specular
                * direct.signum();
            let ambient_color = material.ambient_color.map_or(base, Vec3::from);
            let surface = ambient_color * material.ambient + base * (material.diffuse * direct);

            let reflected_ray = (ray - facing * (2.0 * ray.dot(facing))).normalized();
            let eta = if entering {
                1.0 / material.refraction
            } else {
                material.refraction
            };
            let transmitted = refract(ray, facing, eta);
            // Total internal reflection redirects all transmitted light back inside.
            let reflection = if transmitted.is_none() && material.transparency > 0.0 {
                material.reflection + (1.0 - material.reflection) * material.transparency
            } else {
                material.reflection
            };
            let remaining = 1.0 - material.reflection;
            let mut color = surface * (remaining * (1.0 - material.transparency))
                + Vec3::from(self.scene.sky.sun_color).tint(material.specular_color.into())
                    * (highlight * remaining);
            if reflection > 0.0 {
                let reflected_color =
                    self.trace(point + facing * BIAS, reflected_ray, depth + 1, height);
                let metallic_color = reflected_color.tint(base);
                color =
                    color + reflected_color.mix(metallic_color, material.metallicity) * reflection;
            }
            if let Some(direction) = transmitted
                && material.transparency > 0.0
                && remaining > 0.0
            {
                let mut transmitted_color =
                    self.trace(point - facing * BIAS, direction, depth + 1, height);
                // Tint once on entry, rather than twice for a closed object.
                if entering {
                    transmitted_color = transmitted_color.tint(material.transparent_color.into());
                }
                color = color + transmitted_color * (remaining * material.transparency);
            }
            self.haze(color, distance)
        } else if water.is_finite() {
            let point = origin + ray * water;
            // Approximate the surface footprint so distant fine ripples fade
            // before they become subpixel noise.
            let footprint = 2.0 * self.view.scale * water / (height as f32 * ray.1.abs().max(0.15));
            let normal = self.water_normal(point, footprint);
            let reflected = (ray - normal * (2.0 * ray.dot(normal))).normalized();
            let fresnel = 0.28 + 0.72 * (1.0 - ray.dot(normal).abs().min(1.0)).powi(4);
            let reflection = self.trace(point + reflected * BIAS, reflected, depth + 1, height);
            let surface = Vec3::from(self.scene.water.color)
                .mix(reflection, self.scene.water.reflection * fresnel);
            // A narrow sun highlight catches individual ripple facets.
            let highlight = if self.sun.1 > 0.0 {
                reflected.dot(self.sun).max(0.0).powi(180) * 0.35
            } else {
                0.0
            };
            self.haze(
                surface + Vec3::from(self.scene.sky.sun_color) * highlight,
                water,
            )
        } else {
            self.sky(ray)
        }
    }

    pub fn pick_object(&self, screen: [f32; 2], wireframe: bool) -> Option<usize> {
        let ray = self.view.screen_ray(screen);
        let limit = if wireframe {
            105.0
        } else {
            self.water_distance(self.view.origin, ray).min(105.0)
        };
        let (index, distance, _) = self.closest_object(self.view.origin, ray, limit)?;
        if wireframe || self.terrain_hit(self.view.origin, ray, distance).is_none() {
            Some(index)
        } else {
            None
        }
    }

    fn water_distance(&self, origin: Vec3, ray: Vec3) -> f32 {
        if self.scene.water.visible && ray.1.abs() > 0.00001 {
            let distance = (self.scene.water.level - origin.1) / ray.1;
            if distance > 0.001 {
                return distance;
            }
        }
        f32::INFINITY
    }

    fn closest_object(
        &self,
        origin: Vec3,
        ray: Vec3,
        mut limit: f32,
    ) -> Option<(usize, f32, Vec3)> {
        let mut closest = None;
        for &(index, shape, transform) in &self.objects {
            if let Some((distance, normal)) = object_hit(
                shape,
                self.scene.objects[index].cusgon_sides,
                transform,
                origin,
                ray,
            ) && distance < limit
            {
                limit = distance;
                closest = Some((index, distance, normal));
            }
        }
        closest
    }

    fn sky(&self, ray: Vec3) -> Vec3 {
        let settings = &self.scene.sky;
        let gradient = ray.1.clamp(0.0, 1.0).powf(0.58);
        let glow = ray.dot(self.sun).max(0.0);
        let horizon = Vec3::from(settings.horizon);
        let mut color = horizon.mix(settings.zenith.into(), gradient);
        if settings.clouds > 0.0 && ray.1 > 0.0 {
            // A warped multi-scale noise field avoids the repeated streaks created
            // by summing a handful of sine waves. The softened projection keeps
            // distant cloud detail from aliasing at the horizon.
            // Seed zero preserves the cloud pattern used by older scenes.
            let seed = settings.cloud_seed.wrapping_mul(0x9e37_79b9);
            let x = ray.0 / (ray.1 + 0.22) * 2.4 + (seed & 0xffff) as f32 * 0.01;
            let z = ray.2 / (ray.1 + 0.22) * 2.4 + (seed >> 16) as f32 * 0.01;
            let field = cloud_field(x, z);
            let threshold = 0.69 - settings.clouds * 0.32;
            let density = smoothstep(threshold - 0.055, threshold + 0.10, field);
            let horizon_fade = smoothstep(0.0, 0.10, ray.1);

            // A second density sample toward the sun suggests illuminated edges
            // and darker interiors without tracing an expensive volumetric cloud.
            if density > 0.0 {
                let toward_sun = cloud_field(x + self.sun.0 * 0.08, z + self.sun.2 * 0.08);
                let light = (0.66 + (field - toward_sun) * 2.0).clamp(0.35, 1.0);
                let shadow = Vec3(0.57, 0.62, 0.67);
                let lit = Vec3(0.97, 0.96, 0.93);
                let cloud_color = shadow.mix(lit, light);
                color = color.mix(cloud_color, density * horizon_fade * 0.92);
            }
        }
        let sun = Vec3::from(settings.sun_color);
        color + sun * (settings.sun_glow * glow.powi(20) + glow.powi(1400))
    }

    fn haze(&self, color: Vec3, distance: f32) -> Vec3 {
        color.mix(
            self.scene.sky.horizon.into(),
            1.0 - (-distance * self.scene.sky.haze).exp(),
        )
    }

    /// Compute a stable, irregular ripple normal at the water-plane intersection.
    /// Each noise octave is filtered according to its projected pixel footprint.
    fn water_normal(&self, point: Vec3, footprint: f32) -> Vec3 {
        let settings = &self.scene.water;
        if settings.ripple == 0.0 {
            return Vec3(0.0, 1.0, 0.0);
        }
        let seed = settings.ripple_seed.wrapping_mul(0x9e37_79b9);
        let offset_x = (seed & 0xffff) as f32 * 0.031;
        let offset_z = (seed >> 16) as f32 * 0.031;
        let scale = settings.ripple_scale;
        let height = |x: f32, z: f32| {
            let x = x * scale + offset_x;
            let z = z * scale + offset_z;
            // Stretch the pattern along one axis, then layer finer ripples.
            [(0.8, 0.52), (2.1, 0.32), (5.0, 0.16)]
                .into_iter()
                .map(|(frequency, weight)| {
                    let filter = 1.0 - smoothstep(0.18, 0.65, footprint * scale * frequency);
                    value_noise(x * frequency, z * frequency * 1.8) * weight * filter
                })
                .sum::<f32>()
        };
        let delta = 0.025 / scale;
        let slope_x = (height(point.0 + delta, point.2) - height(point.0 - delta, point.2))
            / (2.0 * delta * scale);
        let slope_z = (height(point.0, point.2 + delta) - height(point.0, point.2 - delta))
            / (2.0 * delta * scale);
        let strength = settings.ripple * 0.045;
        Vec3(-slope_x * strength, 1.0, -slope_z * strength).normalized()
    }

    /// Cache intersection samples only in previews; exports retain exact detail.
    fn terrain_height(&self, x: f32, z: f32) -> f32 {
        if self.preview {
            self.terrain_cache
                .get_or_init(|| {
                    TerrainCache::new(
                        &self.scene.terrain,
                        self.scene.camera.x,
                        self.scene.camera.z,
                    )
                })
                .height(&self.scene.terrain, x, z)
        } else {
            self.scene.terrain.height_at(x, z)
        }
    }

    fn terrain_hit(&self, origin: Vec3, ray: Vec3, limit: f32) -> Option<f32> {
        let terrain = &self.scene.terrain;
        if !terrain.visible {
            return None;
        }
        // Intersect the ray with a conservative vertical interval first. Most
        // sky rays never enter it, so they need no procedural terrain samples.
        let (low, high) = self.terrain_bounds;
        let (mut previous, limit) = if ray.1.abs() < 1e-8 {
            if origin.1 < low || origin.1 > high {
                return None;
            }
            (0.0, limit)
        } else {
            let a = (low - origin.1) / ray.1;
            let b = (high - origin.1) / ray.1;
            let near = a.min(b).max(0.0);
            let far = a.max(b).min(limit);
            if near >= far {
                return None;
            }
            (near, far)
        };
        let above_ground = |distance| {
            let point = origin + ray * distance;
            point.1 > self.terrain_height(point.0, point.2)
        };
        let started_above = above_ground(previous);
        while previous < limit {
            let distance = (previous + self.step).min(limit);
            if above_ground(distance) != started_above {
                let (mut near, mut far) = (previous, distance);
                for _ in 0..6 {
                    let middle = (near + far) * 0.5;
                    if above_ground(middle) == started_above {
                        near = middle;
                    } else {
                        far = middle;
                    }
                }
                return Some(far);
            }
            previous = distance;
        }
        None
    }

    fn light_visibility(&self, point: Vec3, normal: Vec3) -> f32 {
        if normal.dot(self.sun) <= 0.0 || self.sun.1 <= 0.0 {
            return 0.0;
        }
        let origin = point + normal * 0.03;
        if self.scene.terrain.visible
            && (1..=30).any(|step| {
                let sample = origin + self.sun * (step as f32 * 2.0);
                sample.1 < self.terrain_height(sample.0, sample.2)
            })
        {
            return 0.0;
        }
        self.objects
            .iter()
            .fold(1.0, |visibility, &(index, shape, transform)| {
                if object_hit(
                    shape,
                    self.scene.objects[index].cusgon_sides,
                    transform,
                    origin,
                    self.sun,
                )
                .is_some_and(|(distance, _)| distance < 105.0)
                {
                    visibility * self.scene.objects[index].material.transparency
                } else {
                    visibility
                }
            })
    }

    fn ground(&self, point: Vec3) -> Vec3 {
        let Vec3(x, y, z) = point;
        let step = 0.06;
        let terrain = &self.scene.terrain;
        let height = |x: f32, z: f32| {
            terrain.height_at(x, z)
                + terrain
                    .detail
                    .surface_detail(x * terrain.frequency, z * terrain.frequency)
                    * terrain.roughness
        };
        let normal = Vec3(
            height(x - step, z) - height(x + step, z),
            2.0 * step,
            height(x, z - step) - height(x, z + step),
        )
        .normalized();
        let material = &self.scene.materials;
        let rockiness =
            (((1.0 - normal.1) * 1.8 + (y - 2.5) * 0.13) * material.rockiness).clamp(0.0, 1.0);
        let shore = if self.scene.water.visible {
            ((y - self.scene.water.level) / material.beach_width).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let land = Vec3::from(material.grass).mix(material.stone.into(), rockiness);
        let direct = normal.dot(self.sun).max(0.0) * self.light_visibility(point, normal);
        Vec3::from(material.sand).mix(land, shore) * (material.ambient + material.diffuse * direct)
    }
}

/// Smoothly interpolate from zero to one between two thresholds.
fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic two-dimensional value noise with smooth cell boundaries.
fn value_noise(x: f32, y: f32) -> f32 {
    fn lattice(x: i32, y: i32) -> f32 {
        let mut hash = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
        hash ^= hash >> 16;
        hash = hash.wrapping_mul(0x7feb_352d);
        hash ^= hash >> 15;
        hash = hash.wrapping_mul(0x846c_a68b);
        hash ^= hash >> 16;
        (hash >> 8) as f32 / 16_777_215.0
    }

    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let tx = smoothstep(0.0, 1.0, x - x.floor());
    let ty = smoothstep(0.0, 1.0, y - y.floor());
    let a = lattice(ix, iy) * (1.0 - tx) + lattice(ix + 1, iy) * tx;
    let b = lattice(ix, iy + 1) * (1.0 - tx) + lattice(ix + 1, iy + 1) * tx;
    a * (1.0 - ty) + b * ty
}

/// Layer noise at several scales and gently warp it to break up regular shapes.
fn cloud_field(x: f32, y: f32) -> f32 {
    let warp_x = value_noise(x * 0.55 + 17.0, y * 0.55 - 8.0) - 0.5;
    let warp_y = value_noise(x * 0.55 - 11.0, y * 0.55 + 21.0) - 0.5;
    let (x, y) = (x + warp_x * 0.9, y + warp_y * 0.9);
    value_noise(x, y) * 0.53
        + value_noise(x * 2.0 + 13.0, y * 2.0 - 7.0) * 0.27
        + value_noise(x * 4.0 - 5.0, y * 4.0 + 19.0) * 0.13
        + value_noise(x * 8.0 + 31.0, y * 8.0 + 3.0) * 0.07
}

/// Detect high-contrast neighboring pixels in the initial render pass.
fn high_contrast(pixels: &[u8], width: u32, height: u32, x: u32, y: u32) -> bool {
    let index = |x: u32, y: u32| ((y * width + x) * 3) as usize;
    let center = index(x, y);
    let neighbors = [
        (x.saturating_sub(1), y),
        ((x + 1).min(width - 1), y),
        (x, y.saturating_sub(1)),
        (x, (y + 1).min(height - 1)),
    ];
    neighbors.into_iter().any(|(nx, ny)| {
        let other = index(nx, ny);
        (0..3).any(|channel| pixels[center + channel].abs_diff(pixels[other + channel]) >= 20)
    })
}

/// Snell's law, returning None when total internal reflection occurs.
fn refract(ray: Vec3, facing_normal: Vec3, ratio: f32) -> Option<Vec3> {
    let cosine = (-ray.dot(facing_normal)).clamp(0.0, 1.0);
    let discriminant = 1.0 - ratio * ratio * (1.0 - cosine * cosine);
    (discriminant >= 0.0).then(|| {
        (ray * ratio + facing_normal * (ratio * cosine - discriminant.sqrt())).normalized()
    })
}

/// A small, deterministic procedural texture evaluated in the object's local space.
fn texture_value(material: &ObjectMaterial, point: Vec3) -> f32 {
    let p = point * material.pattern_scale;
    match material.pattern {
        TexturePattern::Solid => 0.0,
        TexturePattern::Checker => {
            let parity =
                (p.0.floor() as i32 + p.1.floor() as i32 + p.2.floor() as i32).rem_euclid(2);
            parity as f32
        }
        TexturePattern::Marble => {
            let veins = p.0 * 3.0 + (p.1 * 2.0).sin() + (p.2 * 3.0).sin() * 0.5;
            (0.5 + 0.5 * veins.sin()).powi(4)
        }
    }
}

/// Perturb the surface normal using a finite-difference texture gradient.
fn bump_normal(
    material: &ObjectMaterial,
    transform: ObjectTransform,
    point: Vec3,
    normal: Vec3,
) -> Vec3 {
    if material.bump == 0.0 || material.pattern == TexturePattern::Solid {
        return normal;
    }
    let sample = |offset: Vec3| {
        texture_value(
            material,
            transform.texture_point(point + offset, material.scale_with_object),
        )
    };
    let epsilon = 0.02;
    let gradient = Vec3(
        sample(Vec3(epsilon, 0.0, 0.0)) - sample(Vec3(-epsilon, 0.0, 0.0)),
        sample(Vec3(0.0, epsilon, 0.0)) - sample(Vec3(0.0, -epsilon, 0.0)),
        sample(Vec3(0.0, 0.0, epsilon)) - sample(Vec3(0.0, 0.0, -epsilon)),
    ) * (0.5 / epsilon);
    let tangent_gradient = gradient - normal * gradient.dot(normal);
    (normal - tangent_gradient * (material.bump * 0.1)).normalized()
}

fn grid_opacity(point: Vec3, distance: f32, footprint: f32, ray_slope: f32) -> f32 {
    let coverage = |spacing: f32, width: f32, fade_distance: f32| {
        let stripe = |coordinate: f32, footprint: f32| {
            let nearest = (coordinate / spacing).round() * spacing;
            ((width + footprint * 0.5 - (coordinate - nearest).abs()) / footprint.max(0.001))
                .clamp(0.0, 1.0)
                * (1.0 - footprint / (spacing * 0.5)).clamp(0.0, 1.0)
        };
        let x = stripe(point.0, footprint);
        let z = stripe(point.2, footprint / ray_slope.max(0.05));
        x.max(z) * (1.0 - distance / fade_distance).max(0.0)
    };
    (0.42 * coverage(2.0, 0.037, 55.0)).max(0.68 * coverage(10.0, 0.065, 95.0))
}

#[derive(Clone, Copy)]
pub struct ObjectTransform {
    center: Vec3,
    scale: Vec3,
    axes: [Vec3; 3],
}

impl ObjectTransform {
    pub fn new(object: &Object) -> Self {
        let [(sx, cx), (sy, cy), (sz, cz)] =
            object.rotation.map(|angle| angle.to_radians().sin_cos());
        Self {
            center: object.position.into(),
            scale: object.scale.into(),
            axes: [
                Vec3(cz * cy, sz * cy, -sy),
                Vec3(cz * sy * sx - sz * cx, sz * sy * sx + cz * cx, cy * sx),
                Vec3(cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx),
            ],
        }
    }

    fn rotate(self, vector: Vec3) -> Vec3 {
        let [x, y, z] = self.axes;
        x * vector.0 + y * vector.1 + z * vector.2
    }

    pub fn position(self, [x, y, z]: [f32; 3]) -> Vec3 {
        self.center + self.rotate(Vec3(x * self.scale.0, y * self.scale.1, z * self.scale.2))
    }

    /// Texture coordinates either scale with the object or retain world-sized detail.
    fn texture_point(self, point: Vec3, scale_with_object: bool) -> Vec3 {
        let local = self.local_direction(point - self.center);
        if scale_with_object {
            local
        } else {
            local.tint(self.scale)
        }
    }

    fn local_direction(self, vector: Vec3) -> Vec3 {
        let [x, y, z] = self.axes;
        Vec3(vector.dot(x), vector.dot(y), vector.dot(z)).unscale(self.scale)
    }
}

fn object_hit(
    shape: Shape,
    sides: u8,
    transform: ObjectTransform,
    origin: Vec3,
    ray: Vec3,
) -> Option<(f32, Vec3)> {
    let local_origin = transform.local_direction(origin - transform.center);
    let local_ray = transform.local_direction(ray);
    if matches!(shape, Shape::Cylinder | Shape::Disc) {
        let half_height = if shape == Shape::Disc { 0.12 } else { 1.0 };
        let (distance, normal) = cylinder::intersect(local_origin, local_ray, half_height)?;
        return Some((
            distance,
            transform
                .rotate(normal.unscale(transform.scale))
                .normalized(),
        ));
    }
    if matches!(shape, Shape::Cusgon | Shape::Decagon) {
        let count = if shape == Shape::Decagon {
            10
        } else {
            sides.clamp(3, 32)
        };
        let (distance, normal) = polygon_hit(count, local_origin, local_ray)?;
        return Some((
            distance,
            transform
                .rotate(normal.unscale(transform.scale))
                .normalized(),
        ));
    }
    if !matches!(shape, Shape::Sphere | Shape::Box | Shape::RectangularPrism) {
        return shape_hit(shape, sides, transform, local_origin, local_ray);
    }
    let (near, far) = match shape {
        Shape::Sphere => {
            let a = local_ray.dot(local_ray);
            let b = local_origin.dot(local_ray);
            let c = local_origin.dot(local_origin) - 1.0;
            let discriminant = b * b - a * c;
            if discriminant < 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            ((-b - root) / a, (-b + root) / a)
        }
        Shape::Box | Shape::RectangularPrism => {
            let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
            for (origin, ray) in local_origin
                .components()
                .into_iter()
                .zip(local_ray.components())
            {
                if ray.abs() < 0.000001 {
                    if origin.abs() > 1.0 {
                        return None;
                    }
                    continue;
                }
                let a = (-1.0 - origin) / ray;
                let b = (1.0 - origin) / ray;
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            if far < near {
                return None;
            }
            (near, far)
        }
        _ => unreachable!(),
    };
    let distance = if near > 0.001 { near } else { far };
    if distance <= 0.001 {
        return None;
    }
    let point = local_origin + local_ray * distance;
    let normal = match shape {
        Shape::Sphere => point,
        Shape::Box | Shape::RectangularPrism => {
            let [x, y, z] = point.components();
            if x.abs() >= y.abs().max(z.abs()) {
                Vec3(x.signum(), 0.0, 0.0)
            } else if y.abs() >= z.abs() {
                Vec3(0.0, y.signum(), 0.0)
            } else {
                Vec3(0.0, 0.0, z.signum())
            }
        }
        _ => unreachable!(),
    };
    Some((
        distance,
        transform
            .rotate(normal.unscale(transform.scale))
            .normalized(),
    ))
}

/// Intersect the convex polygon prism by clipping a ray against its planes.
/// Plane normals are cached once for each side count, avoiding trigonometry and
/// repeated field evaluations for every pixel, shadow ray and reflection.
fn polygon_hit(sides: u8, origin: Vec3, ray: Vec3) -> Option<(f32, Vec3)> {
    use std::sync::OnceLock;
    static PLANES: OnceLock<Vec<Vec<(Vec3, f32)>>> = OnceLock::new();
    let planes = PLANES.get_or_init(|| {
        (0..=32)
            .map(|count| {
                if count < 3 {
                    return Vec::new();
                }
                let mut planes = vec![(Vec3(0.0, 1.0, 0.0), 0.16), (Vec3(0.0, -1.0, 0.0), 0.16)];
                let apothem = (std::f32::consts::PI / count as f32).cos();
                for i in 0..count {
                    let angle = std::f32::consts::TAU * (i as f32 + 0.5) / count as f32;
                    let (sin, cos) = angle.sin_cos();
                    planes.push((Vec3(cos, 0.0, sin), apothem));
                }
                planes
            })
            .collect()
    });
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    let (mut near_normal, mut far_normal) = (Vec3(0.0, 0.0, 0.0), Vec3(0.0, 0.0, 0.0));
    for &(normal, offset) in &planes[sides.clamp(3, 32) as usize] {
        let denominator = normal.dot(ray);
        let remaining = offset - normal.dot(origin);
        if denominator.abs() < 1e-8 {
            if remaining < 0.0 {
                return None;
            }
            continue;
        }
        let t = remaining / denominator;
        if denominator < 0.0 {
            if t > near {
                near = t;
                near_normal = normal;
            }
        } else if t < far {
            far = t;
            far_normal = normal;
        }
        if near > far {
            return None;
        }
    }
    if near > 0.001 {
        Some((near, near_normal))
    } else if far > 0.001 {
        Some((far, far_normal))
    } else {
        None
    }
}

/// Signed shape fields for compact primitives, evaluated in object space.
fn shape_field(shape: Shape, sides: u8, p: Vec3) -> f32 {
    let radial = (p.0 * p.0 + p.2 * p.2).sqrt();
    match shape {
        Shape::Disc => (radial - 1.0).max(p.1.abs() - 0.12),
        Shape::Cylinder => (radial - 1.0).max(p.1.abs() - 1.0),
        Shape::Cone => ((radial - (1.0 - p.1) * 0.5) * 0.89).max(p.1.abs() - 1.0),
        Shape::Pyramid => {
            ((p.0.abs().max(p.2.abs()) - (1.0 - p.1) * 0.5) * 0.89).max(p.1.abs() - 1.0)
        }
        Shape::Decagon | Shape::Cusgon => {
            let n = if shape == Shape::Decagon {
                10
            } else {
                sides.clamp(3, 32)
            };
            let mut edge = f32::NEG_INFINITY;
            for i in 0..n {
                let angle = std::f32::consts::TAU * (i as f32 + 0.5) / n as f32;
                edge = edge.max(
                    p.0 * angle.cos() + p.2 * angle.sin() - (std::f32::consts::PI / n as f32).cos(),
                );
            }
            edge.max(p.1.abs() - 0.16)
        }
        Shape::Bean => {
            // Two overlapping lobes form a soft, asymmetric bean silhouette.
            let a = Vec3(p.0 + 0.35, p.1 - 0.15, p.2)
                .dot(Vec3(p.0 + 0.35, p.1 - 0.15, p.2))
                .sqrt()
                - 0.68;
            let b = Vec3(p.0 - 0.3, p.1 + 0.2, p.2)
                .dot(Vec3(p.0 - 0.3, p.1 + 0.2, p.2))
                .sqrt()
                - 0.78;
            let h = (0.5 + 0.5 * (b - a) / 0.35).clamp(0.0, 1.0);
            b * (1.0 - h) + a * h - 0.35 * h * (1.0 - h)
        }
        _ => unreachable!(),
    }
}

/// March a bounded local ray and estimate the normal from the field gradient.
fn shape_hit(
    shape: Shape,
    sides: u8,
    transform: ObjectTransform,
    origin: Vec3,
    ray: Vec3,
) -> Option<(f32, Vec3)> {
    let speed = ray.dot(ray).sqrt();
    if speed < 1e-8 {
        return None;
    }
    let mut t = 0.002;
    for _ in 0..256 {
        let p = origin + ray * t;
        let field = shape_field(shape, sides, p);
        if field.abs() < 0.0005 {
            let e = 0.001;
            let sample = |d| shape_field(shape, sides, p + d);
            let normal = Vec3(
                sample(Vec3(e, 0.0, 0.0)) - sample(Vec3(-e, 0.0, 0.0)),
                sample(Vec3(0.0, e, 0.0)) - sample(Vec3(0.0, -e, 0.0)),
                sample(Vec3(0.0, 0.0, e)) - sample(Vec3(0.0, 0.0, -e)),
            );
            return Some((
                t,
                transform
                    .rotate(normal.unscale(transform.scale))
                    .normalized(),
            ));
        }
        t += (field.abs() * 0.7 / speed).max(0.0005);
        if t > 250.0 {
            break;
        }
    }
    None
}

#[cfg(test)]
#[path = "../Testing/unit/landscape.rs"]
mod tests;

/// One object-aligned image projection, including its world-space texture axes.
struct ImageProjection {
    u: f32,
    v: f32,
    tangent: Vec3,
    bitangent: Vec3,
    weight: f32,
}

/// Use the geometric normal so map details cannot move projection boundaries.
fn image_projections(
    material: &ObjectMaterial,
    transform: ObjectTransform,
    local: Vec3,
    normal: Vec3,
) -> [ImageProjection; 3] {
    use crate::image_material::Mapping;
    let n = transform.axes.map(|axis| normal.dot(axis).abs());
    let weights = match material.mapping {
        Mapping::Planar => [0.0, 1.0, 0.0],
        Mapping::Box => {
            let mut weights = [0.0; 3];
            let index = if n[0] > n[1] && n[0] > n[2] {
                0
            } else if n[1] >= n[2] {
                1
            } else {
                2
            };
            weights[index] = 1.0;
            weights
        }
        Mapping::Triplanar => {
            let w = n.map(|v| v.powi(4));
            let sum = (w[0] + w[1] + w[2]).max(1e-10);
            w.map(|v| v / sum)
        }
    };
    let p = local * material.pattern_scale;
    let coords = [(p.2, p.1, 2, 1), (p.0, p.2, 0, 2), (p.0, p.1, 0, 1)];
    std::array::from_fn(|i| {
        let (u, v, t, b) = coords[i];
        ImageProjection {
            u,
            v,
            tangent: transform.axes[t],
            bitangent: transform.axes[b],
            weight: weights[i],
        }
    })
}

fn sample_projections(
    map: &crate::image_material::ImageMaterial,
    projections: &[ImageProjection; 3],
) -> Vec3 {
    projections
        .iter()
        .filter(|p| p.weight > 0.0)
        .fold(Vec3(0.0, 0.0, 0.0), |sum, p| {
            sum + Vec3::from(map.sample(p.u, p.v)) * p.weight
        })
}

/// Blend surface-relative normal perturbations, keeping a neutral map neutral.
fn mapped_normal(
    material: &ObjectMaterial,
    projections: &[ImageProjection; 3],
    normal: Vec3,
) -> Vec3 {
    let mut result = Vec3(0.0, 0.0, 0.0);
    for p in projections.iter().filter(|p| p.weight > 0.0) {
        let tangent = p.tangent - normal * p.tangent.dot(normal);
        let bitangent = p.bitangent - normal * p.bitangent.dot(normal);
        let mut mapped = normal;
        if let Some(map) = &material.normal_map {
            let rgb = map.sample(p.u, p.v);
            let green = if material.normal_flip_green {
                -1.0
            } else {
                1.0
            };
            let z = (rgb[2] * 2.0 - 1.0).max(0.01);
            mapped = mapped
                + tangent * ((rgb[0] * 2.0 - 1.0) * material.normal_strength / z)
                + bitangent * ((rgb[1] * 2.0 - 1.0) * material.normal_strength * green / z);
        }
        if let Some(map) = &material.height_map {
            let du = 1.0 / map.width.max(1) as f32;
            let dv = 1.0 / map.height.max(1) as f32;
            let dx = (map.sample(p.u + du, p.v)[0] - map.sample(p.u - du, p.v)[0]) / (2.0 * du);
            let dy = (map.sample(p.u, p.v + dv)[0] - map.sample(p.u, p.v - dv)[0]) / (2.0 * dv);
            let scale = material.height_strength * material.pattern_scale;
            mapped = mapped - tangent * (dx * scale) - bitangent * (dy * scale);
        }
        result = result + mapped * p.weight;
    }
    result.normalized()
}
