//! Tests for viewport navigation tests behavior.

use super::*;
use crate::scene::Camera;

#[test]
fn orbit_preserves_distance_and_looks_at_pivot() {
    let mut camera = Camera::default();
    let pivot = [2.0, 1.0, 3.0];
    let distance = |camera: Camera| {
        ((camera.x - pivot[0]).powi(2)
            + (camera.y - pivot[1]).powi(2)
            + (camera.z - pivot[2]).powi(2))
        .sqrt()
    };
    let before = distance(camera);
    orbit_camera(&mut camera, pivot, 1.0, 1.0, 0.1);
    assert!((distance(camera) - before).abs() < 0.0001);
    let (sy, cy) = camera.yaw.to_radians().sin_cos();
    let (sp, cp) = camera.pitch.to_radians().sin_cos();
    let forward = [sy * cp, sp, cy * cp];
    let to_pivot = [
        pivot[0] - camera.x,
        pivot[1] - camera.y,
        pivot[2] - camera.z,
    ];
    assert!(
        (forward
            .into_iter()
            .zip(to_pivot)
            .map(|(a, b)| a * b)
            .sum::<f32>()
            - before)
            .abs()
            < 0.0001
    );
}
