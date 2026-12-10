//! Low-frequency, unoccluded sky fill using three real spherical-harmonic bands.
//!
//! Projects the upper sky once per render job into nine RGB coefficients, then
//! convolves with the Lambert cosine kernel. Returns irradiance divided by pi,
//! so a unit constant environment gives unit diffuse response. This implements
//! the environment-lighting background in Mezieres, section 2.3.1, not his full
//! spherical-light/gradient/GI pipeline. Direct lights and specular stay exact.
//! See ../../../research/lighting/spherical-harmonics-review.md for derivations and error checks.
use super::{Renderer, Vec3};
use std::f64::consts::PI;

const SAMPLES: usize = 1024;

pub(super) struct SkyIrradiance {
    /// Convolved RGB coefficients (E/pi); signed values must be preserved.
    coefficients: [Vec3; 9],
}

impl SkyIrradiance {
    fn project(radiance: impl Fn(Vec3) -> Vec3) -> Self {
        // Accumulate in f64 to reduce cancellation error in nonconstant bands.
        let mut sums = [[0.0_f64; 3]; 9];
        let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
        for sample in 0..SAMPLES {
            // Equal-area deterministic Fibonacci samples, with Y as world up.
            let y = 1.0 - 2.0 * (sample as f64 + 0.5) / SAMPLES as f64;
            let radius = (1.0 - y * y).sqrt();
            let (sin, cos) = (sample as f64 * golden_angle).sin_cos();
            let direction = Vec3((radius * cos) as f32, y as f32, (radius * sin) as f32);
            let color = radiance(direction).components();
            for (sum, basis) in sums.iter_mut().zip(basis(direction)) {
                for (value, color) in sum.iter_mut().zip(color) {
                    *value += f64::from(color) * f64::from(basis);
                }
            }
        }
        // Cosine convolution has band multipliers pi, 2pi/3, pi/4.
        // Divide by pi for the Lambert BRDF; this avoids a hidden pi gain.
        let coefficients = std::array::from_fn(|index| {
            let kernel = match index {
                0 => 1.0,
                1..=3 => 2.0 / 3.0,
                _ => 0.25,
            };
            let weight = 4.0 * PI / SAMPLES as f64 * kernel;
            Vec3::from(sums[index].map(|sum| (sum * weight) as f32))
        });
        Self { coefficients }
    }

    /// `normal` is unit length in the same world frame as projection samples.
    fn evaluate(&self, normal: Vec3) -> Vec3 {
        let value = self
            .coefficients
            .iter()
            .zip(basis(normal))
            .fold(Vec3(0.0, 0.0, 0.0), |sum, (&coefficient, basis)| {
                sum + coefficient * basis
            });
        // Finite-band ringing can produce tiny negative light. Do not clamp
        // coefficients: their signs encode direction, not negative energy.
        Vec3(value.0.max(0.0), value.1.max(0.0), value.2.max(0.0))
    }
}

impl Renderer<'_> {
    /// Artistic sky strength times E/pi; no geometry visibility or bounce terms.
    pub(super) fn sky_fill(&self, normal: Vec3) -> Vec3 {
        let strength = self.scene.sky.diffuse_fill;
        if strength <= 0.0 {
            return Vec3(0.0, 0.0, 0.0);
        }
        self.sky_irradiance
            .get_or_init(|| {
                SkyIrradiance::project(|direction| {
                    if direction.1 > 0.0 {
                        self.sky_background(direction)
                    } else {
                        // No invented illumination from a ground-bounce hemisphere.
                        Vec3(0.0, 0.0, 0.0)
                    }
                })
            })
            .evaluate(normal)
            * strength
    }
}

/// Orthonormal real SH, l=0..2, in a fixed Y-up Cartesian convention.
/// Order: 1; z,y,x; xz,zy,(3y²-1),xy,(x²-z²). Coefficients and evaluation
/// use exactly this convention; do not import external coefficients unconverted.
fn basis(Vec3(x, y, z): Vec3) -> [f32; 9] {
    [
        0.282_094_8,
        0.488_602_52 * z,
        0.488_602_52 * y,
        0.488_602_52 * x,
        1.092_548_5 * x * z,
        1.092_548_5 * z * y,
        0.315_391_57 * (3.0 * y * y - 1.0),
        1.092_548_5 * x * y,
        0.546_274_24 * (x * x - z * z),
    ]
}

#[cfg(test)]
#[path = "../../Testing/unit/sky_irradiance.rs"]
mod tests;
