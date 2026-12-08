//! Exact intersections for capped cylinders and thin discs.
//!
//! Solves the circular wall once and checks the two flat caps, replacing repeated
//! distance-field steps and six normal samples. Ray directions remain unnormalized
//! in object space so the returned distance still uses the world ray's parameter.
//! The caller transforms normals correctly for rotated, nonuniformly scaled objects.
use super::Vec3;

pub(super) fn intersect(origin: Vec3, ray: Vec3, half_height: f32) -> Option<(f32, Vec3)> {
    let mut closest = f32::INFINITY;
    let mut normal = Vec3(0.0, 0.0, 0.0);
    // Caps also handle rays parallel to the cylinder's axis.
    if ray.1.abs() > 1e-8 {
        for sign in [-1.0, 1.0] {
            let distance = (sign * half_height - origin.1) / ray.1;
            let point = origin + ray * distance;
            if distance > 0.001
                && distance < closest
                && point.0 * point.0 + point.2 * point.2 <= 1.0
            {
                closest = distance;
                normal = Vec3(0.0, sign, 0.0);
            }
        }
    }
    let a = ray.0 * ray.0 + ray.2 * ray.2;
    let b = origin.0 * ray.0 + origin.2 * ray.2;
    let c = origin.0 * origin.0 + origin.2 * origin.2 - 1.0;
    let discriminant = b * b - a * c;
    if a > 1e-12 && discriminant >= 0.0 {
        // Stable quadratic roots avoid cancellation for nearly tangent rays.
        let q = -b - discriminant.sqrt().copysign(b);
        let roots = if q.abs() > 1e-12 {
            [q / a, c / q]
        } else {
            [-b / a; 2]
        };
        for distance in roots {
            let point = origin + ray * distance;
            if distance > 0.001 && distance < closest && point.1.abs() <= half_height {
                closest = distance;
                normal = Vec3(point.0, 0.0, point.2);
            }
        }
    }
    closest.is_finite().then_some((closest, normal))
}
