//! Classic direct lighting shared by objects, terrain and water highlights.
//!
//! Sum colored Lambert diffuse and Phong specular terms before the existing
//! material/reflection compositing. Radial lights use bounded inverse-square
//! falloff and finite shadow segments. Transparent blockers filter RGB once per
//! object, an artistic approximation without refracted shadows or caustics.
//! Ambient fill remains independently controlled for the old Bryce aesthetic.
use super::{Renderer, Vec3};

impl Renderer<'_> {
    /// Return diffuse illumination and the untinted Phong highlight separately.
    /// All direction/normal arguments must be unit vectors; `view` faces the eye.
    pub(super) fn direct_lighting(
        &self,
        point: Vec3,
        normal: Vec3,
        geometric_normal: Vec3,
        view: Vec3,
        shininess: f32,
    ) -> (Vec3, Vec3) {
        let mut diffuse = Vec3(0.0, 0.0, 0.0);
        let mut specular = diffuse;
        let mut add = |direction: Vec3, radiance: Vec3| {
            let cosine = normal.dot(direction).max(0.0);
            if cosine <= 0.0 || geometric_normal.dot(direction) <= 0.0 {
                return;
            }
            diffuse = diffuse + radiance * cosine;
            let reflected = normal * (2.0 * cosine) - direction;
            specular = specular + radiance * reflected.dot(view).max(0.0).powf(shininess);
        };
        if self.sun.1 > 0.0 && normal.dot(self.sun) > 0.0 && geometric_normal.dot(self.sun) > 0.0 {
            add(
                self.sun,
                Vec3::from(self.scene.sky.sun_color)
                    .tint(self.sun_transmission(point, geometric_normal)),
            );
        }
        for light in &self.scene.lights {
            if !light.enabled || light.intensity <= 0.0 {
                continue;
            }
            let delta = Vec3::from(light.position) - point;
            let distance_squared = delta.dot(delta);
            // A point exactly at the source has no well-defined light direction.
            if distance_squared < 1e-10 {
                continue;
            }
            let direction = delta * distance_squared.sqrt().recip();
            if normal.dot(direction) <= 0.0 || geometric_normal.dot(direction) <= 0.0 {
                continue;
            }
            let transmission = if light.casts_shadows {
                self.point_transmission(point, geometric_normal, light.position.into())
            } else {
                Vec3(1.0, 1.0, 1.0)
            };
            let attenuation = light.intensity / distance_squared.max(light.falloff_radius.powi(2));
            add(
                direction,
                Vec3::from(light.color).tint(transmission) * attenuation,
            );
        }
        (diffuse, specular)
    }

    /// Retain the short, coarse terrain sun-shadow sampling used by the preview.
    pub(super) fn sun_transmission(&self, point: Vec3, normal: Vec3) -> Vec3 {
        if normal.dot(self.sun) <= 0.0 || self.sun.1 <= 0.0 {
            return Vec3(0.0, 0.0, 0.0);
        }
        let origin = point + normal * 0.03;
        if self.scene.terrain.visible
            && (1..=30).any(|step| {
                let sample = origin + self.sun * (step as f32 * 2.0);
                sample.1 < self.terrain_height(sample.0, sample.2)
            })
        {
            return Vec3(0.0, 0.0, 0.0);
        }
        self.object_transmission(origin, self.sun, self.render_distance)
    }

    /// Trace only as far as the lamp; geometry behind it cannot cast its shadow.
    pub(super) fn point_transmission(&self, point: Vec3, normal: Vec3, light: Vec3) -> Vec3 {
        let origin = point + normal * 0.03;
        let delta = light - origin;
        let distance = delta.dot(delta).sqrt();
        if distance < 1e-5 {
            return Vec3(1.0, 1.0, 1.0);
        }
        let direction = delta * distance.recip();
        if self.scene.terrain.visible
            && (origin.1 < self.terrain_height(origin.0, origin.2)
                || self.terrain_hit(origin, direction, distance).is_some())
        {
            return Vec3(0.0, 0.0, 0.0);
        }
        self.object_transmission(origin, direction, distance)
    }

    pub(super) fn object_transmission(&self, origin: Vec3, direction: Vec3, limit: f32) -> Vec3 {
        let mut transmission = Vec3(1.0, 1.0, 1.0);
        for &(index, _, transform) in &self.objects {
            let object = &self.scene.objects[index];
            if self
                .instance_hit(index, transform, origin, direction, limit)
                .is_some_and(|(distance, _)| distance < limit)
            {
                if object.material.transparency <= 0.0 {
                    return Vec3(0.0, 0.0, 0.0);
                }
                transmission = transmission.tint(object.material.transparent_color.into())
                    * object.material.transparency;
            }
        }
        transmission
    }
}

#[cfg(test)]
#[path = "../../Testing/unit/lighting.rs"]
mod tests;
