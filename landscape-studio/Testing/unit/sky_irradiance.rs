//! Independent analytic and numerical checks for sky SH normalization, axes,
//! truncation error and renderer integration. The ignored exporter creates a
//! repeatable visual comparison without changing normal test-run artifacts.
use super::*;
use crate::scene::{Object, Scene, Shape};

fn normals() -> Vec<Vec3> {
    let mut result = vec![
        Vec3(0.0, 1.0, 0.0),
        Vec3(0.0, -1.0, 0.0),
        Vec3(1.0, 0.0, 0.0),
        Vec3(-1.0, 0.0, 0.0),
        Vec3(0.0, 0.0, 1.0),
        Vec3(0.0, 0.0, -1.0),
    ];
    for y in [-0.8_f32, -0.4, 0.0, 0.4, 0.8] {
        for angle in 0..8 {
            let (sin, cos) = (angle as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let radius = (1.0 - y * y).sqrt();
            result.push(Vec3(radius * cos, y, radius * sin));
        }
    }
    result
}

fn close(actual: Vec3, expected: Vec3, tolerance: f32) {
    for (a, e) in actual.components().into_iter().zip(expected.components()) {
        assert!(
            (a - e).abs() < tolerance,
            "actual {a}, expected {e}, tolerance {tolerance}"
        );
    }
}

#[test]
fn constant_environment_returns_its_color_without_a_pi_gain() {
    let color = Vec3(0.2, 0.5, 0.9);
    let sh = SkyIrradiance::project(|_| color);
    for normal in normals() {
        close(sh.evaluate(normal), color, 0.0003);
    }
}

#[test]
fn linear_radiance_has_the_analytic_two_thirds_directional_response() {
    for axis in [
        Vec3(1.0, 0.0, 0.0),
        Vec3(0.0, 1.0, 0.0),
        Vec3(0.0, 0.0, 1.0),
    ] {
        let sh = SkyIrradiance::project(|direction| {
            Vec3(0.5, 0.5, 0.5) + Vec3(0.2, 0.1, 0.3) * direction.dot(axis)
        });
        for normal in normals() {
            let expected =
                Vec3(0.5, 0.5, 0.5) + Vec3(0.2, 0.1, 0.3) * (2.0 / 3.0 * normal.dot(axis));
            close(sh.evaluate(normal), expected, 0.0003);
        }
    }
}

#[test]
fn upper_hemisphere_has_the_expected_up_side_and_down_response() {
    let sh = SkyIrradiance::project(|direction| {
        if direction.1 > 0.0 {
            Vec3(1.0, 1.0, 1.0)
        } else {
            Vec3(0.0, 0.0, 0.0)
        }
    });
    for normal in normals() {
        close(
            sh.evaluate(normal),
            Vec3(1.0, 1.0, 1.0) * (0.5 + 0.5 * normal.1),
            0.002,
        );
    }
}

/// Equal-area latitude/azimuth quadrature, independent of Fibonacci projection.
fn reference(radiance: impl Fn(Vec3) -> Vec3, normal: Vec3) -> Vec3 {
    let mut sum = [0.0_f64; 3];
    const LATITUDES: usize = 128;
    const AZIMUTHS: usize = 256;
    for row in 0..LATITUDES {
        let y = 1.0 - 2.0 * (row as f64 + 0.5) / LATITUDES as f64;
        let radius = (1.0 - y * y).sqrt();
        for column in 0..AZIMUTHS {
            let phi = 2.0 * PI * (column as f64 + 0.5) / AZIMUTHS as f64;
            let (sin, cos) = phi.sin_cos();
            let direction = Vec3((radius * cos) as f32, y as f32, (radius * sin) as f32);
            let cosine = f64::from(normal.dot(direction).max(0.0));
            for (sum, color) in sum.iter_mut().zip(radiance(direction).components()) {
                *sum += f64::from(color) * cosine;
            }
        }
    }
    // Solid-angle sample weight 4pi/N divided by the Lambert BRDF's pi.
    Vec3::from(sum.map(|value| (value * 4.0 / (LATITUDES * AZIMUTHS) as f64) as f32))
}

#[test]
fn procedural_sky_agrees_with_independent_irradiance_quadrature() {
    let mut scene = Scene::default();
    scene.sky.diffuse_fill = 1.0;
    for clouds in [0.0, 0.7] {
        scene.sky.clouds = clouds;
        let renderer = Renderer::new(&scene, false);
        let mut squared_error = 0.0_f32;
        let mut max_error = 0.0_f32;
        let directions = normals();
        for &normal in &directions {
            let expected = reference(
                |direction| {
                    if direction.1 > 0.0 {
                        renderer.sky_background(direction)
                    } else {
                        Vec3(0.0, 0.0, 0.0)
                    }
                },
                normal,
            );
            let actual = renderer.sky_fill(normal);
            for (a, e) in actual.components().into_iter().zip(expected.components()) {
                squared_error += (a - e).powi(2);
                max_error = max_error.max((a - e).abs());
            }
        }
        let rmse = (squared_error / (directions.len() * 3) as f32).sqrt();
        println!("sky clouds={clouds}: RGB RMSE={rmse:.6}, max absolute error={max_error:.6}");
        assert!(max_error < 0.01, "sky approximation error {max_error}");
    }
}

#[test]
fn fill_is_opt_in_cached_and_does_not_count_the_sun_twice() {
    let mut scene = Scene::default();
    let normal = Vec3(0.0, 1.0, 0.0);
    let renderer = Renderer::new(&scene, false);
    close(renderer.sky_fill(normal), Vec3(0.0, 0.0, 0.0), 1e-8);
    assert!(renderer.sky_irradiance.get().is_none());
    scene.sky.diffuse_fill = 0.5;
    scene.sky.clouds = 0.0;
    let renderer = Renderer::new(&scene, false);
    let half = renderer.sky_fill(normal);
    assert!(renderer.sky_irradiance.get().is_some());
    scene.sky.diffuse_fill = 1.0;
    scene.sky.sun_color = [0.0; 3];
    scene.sky.sun_glow = 0.0;
    close(
        Renderer::new(&scene, false).sky_fill(normal),
        half * 2.0,
        1e-6,
    );
}

#[test]
fn fill_survives_scene_files_and_invalid_strengths_are_rejected() {
    let mut scene = Scene::default();
    let mut old = serde_json::to_value(&scene).unwrap();
    old["sky"].as_object_mut().unwrap().remove("diffuse_fill");
    assert_eq!(
        serde_json::from_value::<Scene>(old)
            .unwrap()
            .sky
            .diffuse_fill,
        0.0
    );
    scene.sky.diffuse_fill = 0.35;
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("sky.terra");
    scene.save(&file).unwrap();
    assert_eq!(Scene::open(&file).unwrap(), scene);
    for invalid in [-0.1, 1.1, f32::NAN] {
        scene.sky.diffuse_fill = invalid;
        assert!(scene.validate().is_err());
    }
}

#[test]
fn diffuse_objects_receive_sky_fill_in_preview_and_export() {
    let mut scene = Scene::blank();
    scene.terrain.visible = false;
    scene.sky.haze = 0.0;
    scene.sky.sun_color = [0.0; 3];
    scene.sky.clouds = 0.0;
    scene.sky.horizon = [0.3, 0.6, 0.9];
    scene.sky.zenith = scene.sky.horizon;
    scene.sky.diffuse_fill = 1.0;
    let mut sphere = Object::new(Shape::Sphere, [0.0; 3]);
    sphere.color = [1.0; 3];
    sphere.material.ambient = 0.0;
    sphere.material.diffuse = 1.0;
    sphere.material.specular = 0.0;
    scene.objects.push(sphere);
    for preview in [true, false] {
        let color =
            Renderer::new(&scene, preview).trace(Vec3(0.0, 5.0, 0.0), Vec3(0.0, -1.0, 0.0), 0, 64);
        close(color, scene.sky.zenith.into(), 0.002);
    }
}

#[test]
#[ignore = "manual sky-fill comparison; set LANDSCAPE_SKY_CHECK_DIR"]
fn export_sky_fill_comparison() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("LANDSCAPE_SKY_CHECK_DIR").expect("set LANDSCAPE_SKY_CHECK_DIR"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    // Build the fixture here so this check does not depend on generated files.
    let mut scene = Scene::blank();
    scene.terrain.preview_grid = false;
    scene.sky.sun_elevation = 35.0;
    scene.sky.sun_azimuth = -60.0;
    scene.sky.haze = 0.0;
    scene.sky.clouds = 0.0;
    scene.materials.grass = [0.4, 0.42, 0.48];
    scene.materials.ambient = 0.1;
    scene.materials.diffuse = 0.8;
    scene.camera.x = 9.0;
    scene.camera.y = 6.0;
    scene.camera.z = -13.0;
    scene.camera.yaw = -30.0;
    scene.camera.pitch = -16.0;
    scene.camera.fov = 48.0;
    scene.width = 640;
    scene.height = 480;
    for (shape, position) in [
        (Shape::Sphere, [-2.0, 1.4, 0.0]),
        (Shape::Box, [1.5, 1.0, 1.0]),
        (Shape::Sphere, [0.0, 0.8, -2.0]),
    ] {
        let mut object = Object::new(shape, position);
        object.color = [0.65, 0.65, 0.65];
        object.material.ambient = 0.08;
        object.material.diffuse = 0.8;
        object.material.specular = 0.5;
        object.material.shininess = 64.0;
        object.scale = [position[1]; 3];
        scene.objects.push(object);
    }
    scene.sky.zenith = [0.16, 0.36, 0.7];
    scene.sky.horizon = [0.6, 0.5, 0.45];
    for strength in [0.0, 0.35] {
        scene.sky.diffuse_fill = strength;
        let name = if strength == 0.0 {
            "classic"
        } else {
            "sky-fill"
        };
        let renderer = Renderer::new(&scene, false);
        let start = std::time::Instant::now();
        let rgb = renderer.rgb(scene.width, scene.height);
        println!(
            "{name} {}x{} export: {:?}",
            scene.width,
            scene.height,
            start.elapsed()
        );
        image::save_buffer(
            directory.join(format!("{name}.png")),
            &rgb,
            scene.width,
            scene.height,
            image::ColorType::Rgb8,
        )
        .unwrap();
    }
    scene.save(&directory.join("sky-fill.terra")).unwrap();
}
