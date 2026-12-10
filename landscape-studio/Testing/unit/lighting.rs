//! Lighting regressions covering falloff, colored shadows, finite shadow rays,
//! scene compatibility and an opt-in visual comparison written outside sources.
use super::*;
use crate::scene::{Object, PointLight, Scene, Shape};

fn dark_scene() -> Scene {
    let mut scene = Scene::blank();
    scene.terrain.visible = false;
    scene.water.visible = false;
    scene.sky.sun_color = [0.0; 3];
    scene.sky.haze = 0.0;
    scene
}

fn light_at(y: f32) -> PointLight {
    PointLight {
        position: [0.0, y, 0.0],
        color: [1.0; 3],
        intensity: 1.0,
        ..PointLight::default()
    }
}

fn illumination(scene: &Scene) -> (Vec3, Vec3) {
    Renderer::new(scene, false).direct_lighting(
        Vec3(0.0, 0.0, 0.0),
        Vec3(0.0, 1.0, 0.0),
        Vec3(0.0, 1.0, 0.0),
        Vec3(0.0, 1.0, 0.0),
        32.0,
    )
}

#[test]
fn point_light_obeys_inverse_square_and_stays_finite_at_source() {
    let mut scene = dark_scene();
    scene.lights.push(light_at(2.0));
    let near = illumination(&scene).0.0;
    scene.lights[0].position[1] = 4.0;
    assert!((near / illumination(&scene).0.0 - 4.0).abs() < 1e-5);
    scene.lights[0].position[1] = 0.1;
    assert!((illumination(&scene).0.0 - 1.0).abs() < 1e-5);
    scene.lights[0].position[1] = 0.0;
    assert_eq!(illumination(&scene).0.components(), [0.0; 3]);
}

#[test]
fn diffuse_uses_light_color_and_cosine_while_back_faces_stay_dark() {
    let mut scene = dark_scene();
    let mut light = light_at(2.0);
    light.position = [3.0_f32.sqrt(), 1.0, 0.0]; // distance 2, cosine 1/2
    light.color = [1.0, 0.5, 0.0];
    scene.lights.push(light);
    let (diffuse, _) = illumination(&scene);
    assert!((diffuse.0 - 0.125).abs() < 1e-5);
    assert!((diffuse.1 - 0.0625).abs() < 1e-5);
    assert_eq!(diffuse.2, 0.0);
    scene.lights[0].position[1] = -1.0;
    let (diffuse, specular) = illumination(&scene);
    assert_eq!(diffuse.components(), [0.0; 3]);
    assert_eq!(specular.components(), [0.0; 3]);
}

#[test]
fn transparent_blockers_filter_diffuse_and_highlights_equally() {
    let mut scene = dark_scene();
    scene.lights.push(light_at(6.0));
    let clear = illumination(&scene);
    let mut blocker = Object::new(Shape::Sphere, [0.0, 3.0, 0.0]);
    blocker.material.transparency = 0.4;
    blocker.material.transparent_color = [1.0, 0.5, 0.25];
    scene.objects.push(blocker);
    let filtered = illumination(&scene);
    for (actual, original) in [(filtered.0, clear.0), (filtered.1, clear.1)] {
        for ((value, before), tint) in actual
            .components()
            .into_iter()
            .zip(original.components())
            .zip([0.4, 0.2, 0.1])
        {
            assert!((value / before - tint).abs() < 1e-5);
        }
    }
    scene.objects[0].material.transparency = 0.0;
    assert_eq!(illumination(&scene).0.components(), [0.0; 3]);
    assert_eq!(illumination(&scene).1.components(), [0.0; 3]);
    scene.lights[0].casts_shadows = false;
    assert_eq!(illumination(&scene).0.components(), clear.0.components());
}

#[test]
fn objects_beyond_the_light_do_not_cast_shadows() {
    let mut scene = dark_scene();
    scene.lights.push(light_at(3.0));
    let clear = illumination(&scene).0.components();
    scene
        .objects
        .push(Object::new(Shape::Sphere, [0.0, 6.0, 0.0]));
    assert_eq!(illumination(&scene).0.components(), clear);
}

#[test]
fn terrain_blocks_local_lights_but_clear_paths_remain_lit() {
    let mut scene = dark_scene();
    scene.terrain.visible = true;
    let renderer = Renderer::new(&scene, false);
    let point = Vec3(0.0, 1.0, 0.0);
    let normal = Vec3(1.0, 0.0, 0.0);
    assert_eq!(
        renderer
            .point_transmission(point, normal, Vec3(3.0, -2.0, 0.0))
            .components(),
        [0.0; 3]
    );
    assert_eq!(
        renderer
            .point_transmission(point, normal, Vec3(3.0, 2.0, 0.0))
            .components(),
        [1.0; 3]
    );
}

#[test]
fn colored_sun_and_transparent_shadows_affect_both_lighting_terms() {
    let mut scene = dark_scene();
    scene.sky.sun_elevation = 90.0;
    scene.sky.sun_color = [1.0, 0.5, 0.25];
    let clear = illumination(&scene);
    assert!((clear.0.1 - 0.5).abs() < 1e-5);
    let mut blocker = Object::new(Shape::Sphere, [0.0, 3.0, 0.0]);
    blocker.material.transparency = 0.25;
    scene.objects.push(blocker);
    let shadowed = illumination(&scene);
    assert!((shadowed.0.0 / clear.0.0 - 0.25).abs() < 1e-5);
    assert!((shadowed.1.0 / clear.1.0 - 0.25).abs() < 1e-5);
}

#[test]
fn enabled_lights_add_and_disabled_lights_contribute_nothing() {
    let mut scene = dark_scene();
    scene.lights.push(light_at(2.0));
    let single = illumination(&scene).0.0;
    scene.lights.push(light_at(2.0));
    assert!((illumination(&scene).0.0 - 2.0 * single).abs() < 1e-5);
    scene.lights[1].enabled = false;
    assert_eq!(illumination(&scene).0.0, single);
}

#[test]
fn object_shading_receives_local_lights_in_preview_and_export() {
    let mut scene = dark_scene();
    let mut object = Object::new(Shape::Sphere, [0.0; 3]);
    object.color = [1.0; 3];
    object.material.ambient = 0.0;
    object.material.diffuse = 1.0;
    object.material.specular = 0.0;
    scene.objects.push(object);
    scene.lights.push(PointLight {
        position: [0.0, 0.0, -3.0],
        color: [1.0, 0.5, 0.0],
        intensity: 1.0,
        ..PointLight::default()
    });
    for preview in [true, false] {
        let color =
            Renderer::new(&scene, preview).trace(Vec3(0.0, 0.0, -5.0), Vec3(0.0, 0.0, 1.0), 0, 64);
        assert!((color.0 - 0.25).abs() < 1e-5);
        assert!((color.1 - 0.125).abs() < 1e-5);
        assert_eq!(color.2, 0.0);
    }
}

#[test]
fn lights_round_trip_old_scenes_default_empty_and_invalid_lights_fail() {
    let mut scene = dark_scene();
    scene.lights.push(light_at(4.0));
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("lights.terra");
    scene.save(&path).unwrap();
    assert_eq!(Scene::open(&path).unwrap(), scene);
    let mut old = serde_json::to_value(&scene).unwrap();
    old.as_object_mut().unwrap().remove("lights");
    assert!(
        serde_json::from_value::<Scene>(old)
            .unwrap()
            .lights
            .is_empty()
    );
    for light in [
        PointLight {
            intensity: f32::NAN,
            ..light_at(4.0)
        },
        PointLight {
            falloff_radius: 0.0,
            ..light_at(4.0)
        },
        PointLight {
            position: [f32::INFINITY, 0.0, 0.0],
            ..light_at(4.0)
        },
        PointLight {
            color: [-0.1, 0.0, 0.0],
            ..light_at(4.0)
        },
    ] {
        scene.lights = vec![light];
        assert!(scene.validate().is_err());
    }
    scene.lights = vec![light_at(4.0); crate::scene::MAX_LIGHTS + 1];
    assert!(scene.validate().is_err());
}

#[test]
#[ignore = "manual lighting comparison; set LANDSCAPE_LIGHTING_CHECK_DIR"]
fn export_classic_lighting_comparison() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("LANDSCAPE_LIGHTING_CHECK_DIR").expect("set LANDSCAPE_LIGHTING_CHECK_DIR"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut scene = Scene::blank();
    scene.terrain.preview_grid = false;
    scene.sky.sun_elevation = -8.0;
    scene.sky.haze = 0.0;
    scene.sky.horizon = [0.12, 0.14, 0.2];
    scene.sky.zenith = [0.015, 0.025, 0.065];
    scene.materials.grass = [0.4, 0.42, 0.48];
    scene.materials.ambient = 0.12;
    scene.materials.diffuse = 0.8;
    scene.camera.x = 9.0;
    scene.camera.y = 6.0;
    scene.camera.z = -13.0;
    scene.camera.yaw = -30.0;
    scene.camera.pitch = -16.0;
    scene.camera.fov = 48.0;
    for (shape, position, color) in [
        (Shape::Sphere, [-2.0, 1.4, 0.0], [0.65, 0.7, 0.8]),
        (Shape::Box, [1.5, 1.0, 1.0], [0.55, 0.45, 0.33]),
        (Shape::Sphere, [0.0, 0.8, -2.0], [0.4, 0.5, 0.55]),
    ] {
        let mut object = Object::new(shape, position);
        object.color = color;
        object.material.ambient = 0.08;
        object.material.diffuse = 0.8;
        object.material.specular = 0.5;
        object.material.shininess = 64.0;
        object.scale = [position[1]; 3];
        scene.objects.push(object);
    }
    scene.width = 640;
    scene.height = 480;
    for enabled in [false, true] {
        if enabled {
            scene.lights = vec![
                PointLight {
                    position: [-4.0, 5.0, -3.0],
                    intensity: 55.0,
                    color: [1.0, 0.7, 0.38],
                    ..PointLight::default()
                },
                PointLight {
                    position: [4.0, 4.0, 3.0],
                    intensity: 45.0,
                    color: [0.3, 0.55, 1.0],
                    ..PointLight::default()
                },
            ];
        }
        let name = if enabled {
            "radial-lights"
        } else {
            "ambient-only"
        };
        let pixels = Renderer::new(&scene, false).rgb(scene.width, scene.height);
        image::save_buffer(
            directory.join(format!("{name}.png")),
            &pixels,
            scene.width,
            scene.height,
            image::ColorType::Rgb8,
        )
        .unwrap();
    }
    scene.save(&directory.join("radial-lights.terra")).unwrap();
}
