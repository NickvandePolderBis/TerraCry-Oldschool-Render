//! Renderer regression tests for lighting, geometry and material sampling.

use super::*;

fn empty_scene() -> Scene {
    let mut scene = Scene::blank();
    scene.terrain.visible = false;
    scene.water.visible = false;
    scene.sky.horizon = [0.0; 3];
    scene.sky.zenith = [0.0; 3];
    scene.sky.sun_color = [0.0; 3];
    scene.sky.haze = 0.0;
    scene.camera.x = 0.0;
    scene.camera.y = 0.0;
    scene.camera.z = -5.0;
    scene.camera.yaw = 0.0;
    scene.camera.pitch = 0.0;
    scene
}

fn ambient_sphere(position: [f32; 3], color: [f32; 3]) -> Object {
    let mut object = Object::new(Shape::Sphere, position);
    object.color = color;
    object.material.ambient = 1.0;
    object.material.diffuse = 0.0;
    object.material.specular = 0.0;
    object
}

#[test]
fn image_texture_tint_and_material_ambience_affect_rendered_objects() {
    let mut scene = empty_scene();
    let mut object = ambient_sphere([0.0; 3], [0.2, 0.3, 0.4]);
    object.material.image = Some(crate::image_material::ImageMaterial {
        width: 1,
        height: 1,
        pixels: vec![128, 200, 255],
    });
    scene.objects.push(object);
    let render = |scene: &Scene| {
        Renderer::new(scene, false)
            .trace(Vec3(0.0, 0.0, -5.0), Vec3(0.0, 0.0, 1.0), 0, 64)
            .components()
    };
    let original = render(&scene);
    assert!((original[0] - 128.0 / 255.0).abs() < 0.001);
    scene.objects[0].material.image_tint = [1.0, 0.25, 0.0];
    let tinted = render(&scene);
    assert!((tinted[0] - original[0]).abs() < 0.001);
    assert!((tinted[1] - original[1] * 0.25).abs() < 0.001);
    assert!(tinted[2] < 0.001);
    scene.objects[0].material.ambient = 0.5;
    assert!((render(&scene)[0] - tinted[0] * 0.5).abs() < 0.001);

    let material = &scene.objects[0].material;
    let serialized = serde_json::to_value(material).unwrap();
    assert_eq!(serde_json::from_value::<ObjectMaterial>(serialized.clone()).unwrap(), *material);
    let mut legacy = serialized;
    legacy.as_object_mut().unwrap().remove("image_tint");
    assert_eq!(serde_json::from_value::<ObjectMaterial>(legacy).unwrap().image_tint, [1.0; 3]);
}

#[test]
fn cloud_seed_changes_the_pattern_reproducibly() {
    let mut scene = empty_scene();
    scene.sky.clouds = 0.6;
    let rays: Vec<_> = (0..20)
        .map(|x| Vec3((x as f32 - 10.0) * 0.07, 0.4, 1.0).normalized())
        .collect();
    let colors = |scene: &Scene| {
        let renderer = Renderer::new(scene, false);
        rays.iter()
            .map(|&ray| renderer.sky(ray).components())
            .collect::<Vec<_>>()
    };
    let original = colors(&scene);
    assert_eq!(original, colors(&scene));
    scene.sky.cloud_seed = 1;
    assert_ne!(original, colors(&scene));
    scene.sky.cloud_seed = 0;
    assert_eq!(original, colors(&scene));
}

#[test]
fn water_ripples_are_repeatable_seeded_and_can_be_disabled() {
    let mut scene = empty_scene();
    scene.water.ripple = 1.0;
    let point = Vec3(2.7, 0.0, -1.3);
    let normal = Renderer::new(&scene, true)
        .water_normal(point, 0.01)
        .components();
    assert_eq!(
        normal,
        Renderer::new(&scene, false)
            .water_normal(point, 0.01)
            .components()
    );
    scene.water.ripple_seed = 1;
    let different = Renderer::new(&scene, false)
        .water_normal(point, 0.01)
        .components();
    assert_ne!(normal, different);
    scene.water.ripple = 0.0;
    assert_eq!(
        Renderer::new(&scene, false)
            .water_normal(point, 0.01)
            .components(),
        [0.0, 1.0, 0.0]
    );
}

#[test]
fn water_extends_to_horizon_beyond_geometry_limit() {
    let mut scene = empty_scene();
    scene.water.visible = true;
    scene.water.reflection = 0.0;
    scene.water.color = [0.2, 0.4, 0.6];
    let renderer = Renderer::new(&scene, false);
    let ray = Vec3(0.0, -0.01, 1.0).normalized();
    let color = renderer.trace(Vec3(0.0, 2.0, 0.0), ray, 0, 64);
    assert!((color.2 - 0.6).abs() < 0.001);
}

#[test]
fn cloud_cover_increases_visible_clouds_in_preview_and_export() {
    let mut scene = empty_scene();
    scene.sky.horizon = [0.2, 0.3, 0.4];
    scene.sky.zenith = [0.2, 0.3, 0.4];
    scene.sky.clouds = 0.0;
    let rays: Vec<_> = (0..20)
        .flat_map(|x| {
            (0..12).map(move |y| {
                Vec3((x as f32 - 10.0) * 0.07, 0.15 + y as f32 * 0.04, 1.0).normalized()
            })
        })
        .collect();
    let clear: Vec<_> = rays
        .iter()
        .map(|&ray| Renderer::new(&scene, true).sky(ray))
        .collect();
    scene.sky.clouds = 0.8;
    let preview = Renderer::new(&scene, true);
    let export = Renderer::new(&scene, false);
    let mut changed = 0;
    for (&ray, clear_color) in rays.iter().zip(clear) {
        let preview_color = preview.sky(ray);
        let export_color = export.sky(ray);
        assert_eq!(preview_color.components(), export_color.components());
        if preview_color.0 > clear_color.0 + 0.1 {
            changed += 1;
        }
    }
    assert!(changed > 20);
}

#[test]
fn refraction_bends_toward_normal_and_handles_total_internal_reflection() {
    let normal = Vec3(0.0, 0.0, -1.0);
    let ray = Vec3(0.6, 0.0, 0.8);
    let transmitted = refract(ray, normal, 1.0 / 1.5).unwrap();
    assert!((transmitted.0 - 0.4).abs() < 0.0001);
    assert!(refract(ray, normal, 2.0).is_none());
}

#[test]
fn reflection_traces_other_objects() {
    let mut scene = empty_scene();
    let mut mirror = ambient_sphere([0.0, 0.0, 0.0], [0.0; 3]);
    mirror.material.reflection = 1.0;
    scene.objects = vec![mirror, ambient_sphere([0.0, 0.0, -8.0], [1.0, 0.0, 0.0])];
    let color =
        Renderer::new(&scene, false).trace(Vec3(0.0, 0.0, -5.0), Vec3(0.0, 0.0, 1.0), 0, 64);
    assert!(color.0 > 0.9 && color.1 < 0.01);
}

#[test]
fn transparent_object_reveals_and_tints_scene_behind_it() {
    let mut scene = empty_scene();
    let mut glass = ambient_sphere([0.0, 0.0, 0.0], [0.0; 3]);
    glass.material.transparency = 1.0;
    glass.material.refraction = 1.0;
    glass.material.transparent_color = [0.25, 1.0, 1.0];
    scene.objects = vec![glass, ambient_sphere([0.0, 0.0, 4.0], [1.0, 1.0, 0.0])];
    let color =
        Renderer::new(&scene, false).trace(Vec3(0.0, 0.0, -5.0), Vec3(0.0, 0.0, 1.0), 0, 64);
    assert!((color.0 - 0.25).abs() < 0.01 && color.1 > 0.99);
}

#[test]
fn transparent_objects_partially_transmit_sunlight() {
    let mut scene = empty_scene();
    scene.sky.sun_elevation = 90.0;
    let mut object = ambient_sphere([0.0, 3.0, 0.0], [1.0; 3]);
    object.material.transparency = 0.4;
    scene.objects.push(object);
    let visibility =
        Renderer::new(&scene, false).sun_transmission(Vec3(0.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0));
    assert!(
        visibility
            .components()
            .iter()
            .all(|v| (v - 0.4).abs() < 0.0001)
    );
}

#[test]
fn antialiasing_produces_intermediate_edge_colors() {
    let mut scene = empty_scene();
    scene
        .objects
        .push(ambient_sphere([0.0, 0.0, 0.0], [1.0; 3]));
    scene.antialiasing = Antialiasing::None;
    let unfiltered = Renderer::new(&scene, false).rgb(64, 64);
    assert!(unfiltered.iter().all(|&value| value == 0 || value == 255));
    scene.antialiasing = Antialiasing::Regular;
    let antialiased = Renderer::new(&scene, false).rgb(64, 64);
    assert!(antialiased.iter().any(|&value| value > 0 && value < 255));
    assert_ne!(unfiltered, antialiased);
}

mod material_scale_tests {
    use super::*;

    #[test]
    fn texture_coordinates_follow_object_scale_only_when_enabled() {
        let mut object = Object::new(Shape::Sphere, [0.0; 3]);
        object.scale = [2.0, 3.0, 4.0];
        let transform = ObjectTransform::new(&object);
        assert_eq!(
            transform
                .texture_point(Vec3(2.0, 3.0, 4.0), true)
                .components(),
            [1.0; 3]
        );
        assert_eq!(
            transform
                .texture_point(Vec3(2.0, 3.0, 4.0), false)
                .components(),
            [2.0, 3.0, 4.0]
        );
    }
}

#[test]
fn new_shapes_intersect_and_cusgon_sides_change_geometry() {
    for shape in Shape::ALL {
        let object = Object::new(shape, [0.0; 3]);
        let hit = object_hit(
            shape,
            object.cusgon_sides,
            object.torus_square_profile,
            ObjectTransform::new(&object),
            Vec3(0.0, 0.0, -5.0),
            Vec3(0.0, 0.0, 1.0),
        );
        assert!(
            hit.is_some(),
            "{} should intersect a central ray",
            shape.label()
        );
        let serialized = serde_json::to_string(&object).unwrap();
        assert_eq!(serde_json::from_str::<Object>(&serialized).unwrap(), object);
    }
    let p = Vec3(0.85, 0.0, 0.0);
    assert_ne!(
        shape_field(Shape::Cusgon, 3, p),
        shape_field(Shape::Cusgon, 6, p)
    );
}

#[test]
fn polygon_intersections_cover_caps_sides_inside_and_parallel_misses() {
    for sides in [3, 10, 21, 32] {
        let (t, normal) = polygon_hit(sides, Vec3(0.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0)).unwrap();
        assert!((t - 2.84).abs() < 0.0001);
        assert_eq!(normal.components(), [0.0, 1.0, 0.0]);
        let (t, normal) = polygon_hit(sides, Vec3(0.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0)).unwrap();
        assert!((t - 0.16).abs() < 0.0001);
        assert_eq!(normal.components(), [0.0, 1.0, 0.0]);
        assert!(polygon_hit(sides, Vec3(2.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0)).is_none());
        let (t, normal) = polygon_hit(sides, Vec3(0.0, 0.0, -3.0), Vec3(0.0, 0.0, 1.0)).unwrap();
        let hit = Vec3(0.0, 0.0, -3.0) + Vec3(0.0, 0.0, 1.0) * t;
        assert!(shape_field(Shape::Cusgon, sides, hit).abs() < 0.0001);
        assert!(normal.2 < 0.0);
    }
}

#[test]
fn terrain_profiles_preserve_legacy_defaults_and_conservative_bounds() {
    use crate::scene::{Terrain, TerrainDetail};
    let old: Terrain = serde_json::from_str("{}").unwrap();
    assert_eq!(old.detail, TerrainDetail::Classic);
    for detail in TerrainDetail::ALL {
        let mut terrain = Terrain {
            detail,
            ..Terrain::default()
        };
        terrain.hills[0].height = -8.0;
        terrain.brush(0.0, 4.0, 5.0, -6.0);
        let (low, high) = terrain.height_bounds();
        for z in -20..60 {
            for x in -40..40 {
                assert!((low..=high).contains(&terrain.height_at(x as f32 * 0.8, z as f32)));
            }
        }
        let copy: Terrain =
            serde_json::from_str(&serde_json::to_string(&terrain).unwrap()).unwrap();
        assert_eq!(copy, terrain);
    }
}

#[test]
fn terrain_bounds_keep_entry_and_exit_hits_and_reject_sky() {
    let scene = Scene::blank();
    for preview in [false, true] {
        let renderer = Renderer::new(&scene, preview);
        assert!(
            renderer
                .terrain_hit(Vec3(0.0, 5.0, 0.0), Vec3(0.0, 1.0, 0.0), 105.0)
                .is_none()
        );
        for (height, direction) in [(5.0, -1.0), (-5.0, 1.0)] {
            let distance = renderer
                .terrain_hit(Vec3(0.0, height, 0.0), Vec3(0.0, direction, 0.0), 105.0)
                .unwrap();
            assert!((distance - 5.0).abs() < 0.001);
        }
    }
}

#[test]
fn terrain_cache_interpolates_grid_and_falls_back_outside_it() {
    let terrain = crate::scene::Terrain::default();
    let cache = TerrainCache::new(&terrain, 0.0, 0.0);
    for (x, z) in [(0.0, 0.0), (12.0, 24.0), (-40.0, -12.0), (130.0, 140.0)] {
        assert!((cache.height(&terrain, x, z) - terrain.height_at(x, z)).abs() < 0.001);
    }
    // Export renderers must never substitute the sampled preview surface.
    let scene = Scene::default();
    let renderer = Renderer::new(&scene, false);
    assert_eq!(
        renderer.terrain_height(0.17, 3.91),
        terrain.height_at(0.17, 3.91)
    );
}

#[test]
fn exact_cylinders_handle_caps_inside_tangents_and_scaled_objects() {
    for (shape, height) in [(Shape::Cylinder, 1.0), (Shape::Disc, 0.12)] {
        let (t, n) =
            cylinder::intersect(Vec3(0.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0), height).unwrap();
        assert!((t - (3.0 - height)).abs() < 1e-5);
        assert_eq!(n.components(), [0.0, 1.0, 0.0]);
        let (t, _) = cylinder::intersect(Vec3(0.0, 0.0, 0.0), Vec3(1.0, 0.0, 0.0), height).unwrap();
        assert_eq!(t, 1.0);
        let (t, _) =
            cylinder::intersect(Vec3(1.0, 0.0, -3.0), Vec3(0.0, 0.0, 1.0), height).unwrap();
        assert_eq!(t, 3.0);
        assert!(cylinder::intersect(Vec3(2.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0), height).is_none());
        let mut object = Object::new(shape, [0.0; 3]);
        object.scale = [2.0, 3.0, 4.0];
        object.rotation[1] = 90.0;
        let (t, n) = object_hit(
            shape,
            6,
            false,
            ObjectTransform::new(&object),
            Vec3(0.0, 0.0, -5.0),
            Vec3(0.0, 0.0, 1.0),
        )
        .unwrap();
        assert!((t - 3.0).abs() < 1e-4);
        assert!(n.2 < -0.999);
    }
}

#[test]
fn box_mapping_varies_with_height_on_vertical_faces() {
    let object = Object::new(Shape::Box, [0.0; 3]);
    let transform = ObjectTransform::new(&object);
    let mut material = object.material.clone();
    material.mapping = crate::image_material::Mapping::Box;
    let a = image_projections(
        &material,
        transform,
        Vec3(1.0, 0.0, 0.0),
        Vec3(1.0, 0.0, 0.0),
    );
    let b = image_projections(
        &material,
        transform,
        Vec3(1.0, 0.5, 0.0),
        Vec3(1.0, 0.0, 0.0),
    );
    assert_eq!(a[0].weight, 1.0);
    assert_ne!(a[0].v, b[0].v);
    material.mapping = crate::image_material::Mapping::Triplanar;
    let blended = image_projections(
        &material,
        transform,
        Vec3(0.0, 0.0, 0.0),
        Vec3(1.0, 1.0, 1.0).normalized(),
    );
    for projection in blended {
        assert!((projection.weight - 1.0 / 3.0).abs() < 1e-5);
    }
}

#[test]
fn preview_terrain_does_not_change_with_camera_or_cache_boundary() {
    let terrain = crate::scene::Terrain::default();
    let original = TerrainCache::new(&terrain, 0.0, 0.0);
    for (cx, cz) in [(0.19, -0.31), (13.0, -26.0), (1000.0, 1000.0)] {
        let moved = TerrainCache::new(&terrain, cx, cz);
        for (x, z) in [(0.17, 3.91), (-12.81, -25.61), (420.13, 420.27)] {
            assert_eq!(
                original.height(&terrain, x, z),
                moved.height(&terrain, x, z)
            );
        }
    }
}

#[test]
fn distant_objects_render_and_pick_through_400_units() {
    for shape in Shape::ALL {
        let mut scene = empty_scene();
        let mut object = ambient_sphere([0.0, 0.0, 320.0], [1.0, 0.0, 0.0]);
        object.shape = shape;
        scene.objects.push(object);
        let renderer = Renderer::new(&scene, true);
        assert_eq!(
            renderer.pick_object([0.0, 0.0], false),
            Some(0),
            "{shape:?}"
        );
        assert!(renderer.rgb(1, 1)[0] > 200, "{shape:?}");
        scene.objects[0].position[2] = 410.0;
        assert_eq!(
            Renderer::new(&scene, true).pick_object([0.0, 0.0], false),
            None
        );
    }
}

#[test]
fn configured_distance_controls_rendering_and_selection_for_all_shapes() {
    for shape in Shape::ALL {
        let mut scene = empty_scene();
        let mut object = ambient_sphere([0.0, 0.0, 600.0], [1.0, 0.0, 0.0]);
        object.shape = shape;
        scene.objects.push(object);
        for preview in [true, false] {
            let short = Renderer::new(&scene, preview).with_distance(200.0);
            let long = Renderer::new(&scene, preview).with_distance(800.0);
            assert_eq!(short.pick_object([0.0, 0.0], false), None);
            assert_eq!(long.pick_object([0.0, 0.0], false), Some(0), "{shape:?}");
            assert_eq!(short.rgb(1, 1)[0], 0);
            assert!(long.rgb(1, 1)[0] > 200, "{shape:?}");
        }
    }
}

/// Isolate grazing-angle costs using the canyon template, including cache builds.
/// Run explicitly with --ignored --nocapture; timings are diagnostic, not assertions.
#[test]
#[ignore = "manual canyon performance diagnosis"]
fn benchmark_canyon_view_costs() {
    let original = crate::scene_templates::build(4).unwrap();
    for (name, distance) in [
        ("canyon", 105.0),
        ("canyon", 400.0),
        ("canyon", 800.0),
        ("side view", 400.0),
        ("side view no water", 400.0),
        ("side view no secondary rays", 400.0),
        ("inside hill", 400.0),
        ("side view warm cache", 400.0),
        ("canyon warm cache", 400.0),
        ("no water", 400.0),
        ("no objects", 400.0),
        ("no terrain", 400.0),
        ("no secondary rays", 400.0),
    ] {
        let mut scene = original.clone();
        match name {
            "side view" | "side view warm cache" => scene.camera.yaw -= 90.0,
            "side view no water" => {
                scene.camera.yaw -= 90.0;
                scene.water.visible = false;
            }
            "side view no secondary rays" => {
                scene.camera.yaw -= 90.0;
                scene.ray_depth = 1;
            }
            "inside hill" => {
                scene.camera.x = -9.0;
                scene.camera.y = 3.0;
                scene.camera.z = 12.0;
            }
            "no water" => scene.water.visible = false,
            "no objects" => scene.objects.clear(),
            "no terrain" => scene.terrain.visible = false,
            "no secondary rays" => scene.ray_depth = 1,
            _ => {}
        }
        let warm = Renderer::new(&scene, true).with_distance(distance);
        if name.contains("warm cache") {
            std::hint::black_box(warm.rgb(520, 390));
        }
        let mut times = Vec::new();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let pixels = if name.contains("warm cache") {
                warm.rgb(520, 390)
            } else {
                Renderer::new(&scene, true)
                    .with_distance(distance)
                    .rgb(520, 390)
            };
            std::hint::black_box(pixels);
            times.push(start.elapsed().as_millis());
        }
        times.sort();
        eprintln!(
            "{name}, distance {distance}: median {} ms ({times:?})",
            times[2]
        );
    }
}

#[test]
fn torus_has_an_open_center_and_intersectable_tube() {
    let object = Object::new(Shape::Torus, [0.0; 3]);
    let transform = ObjectTransform::new(&object);
    assert!(
        object_hit(
            Shape::Torus,
            6,
            false,
            transform,
            Vec3(0.0, 3.0, 0.0),
            Vec3(0.0, -1.0, 0.0)
        )
        .is_none()
    );
    let (distance, normal) = object_hit(
        Shape::Torus,
        6,
        false,
        transform,
        Vec3(0.7, 3.0, 0.0),
        Vec3(0.0, -1.0, 0.0),
    )
    .unwrap();
    assert!((distance - 2.7).abs() < 0.01);
    assert!(normal.1 > 0.99);
}

#[test]
fn square_torus_has_flat_faces_and_an_open_center() {
    let mut object = Object::new(Shape::Torus, [0.0; 3]);
    object.torus_square_profile = true;
    let transform = ObjectTransform::new(&object);
    let hit = |origin, ray| object_hit(Shape::Torus, 6, true, transform, origin, ray);
    assert!(hit(Vec3(0.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0)).is_none());
    let (distance, normal) = hit(Vec3(0.9, 3.0, 0.0), Vec3(0.0, -1.0, 0.0)).unwrap();
    assert!((distance - 2.7).abs() < 0.01);
    assert!(normal.1 > 0.99);
    let (distance, normal) = hit(Vec3(0.0, 0.0, 0.0), Vec3(1.0, 0.0, 0.0)).unwrap();
    assert!((distance - 0.4).abs() < 0.01);
    assert!(normal.0 < -0.99);
    let json = serde_json::to_string(&object).unwrap();
    assert_eq!(serde_json::from_str::<Object>(&json).unwrap(), object);
    let mut legacy = serde_json::to_value(&object).unwrap();
    legacy.as_object_mut().unwrap().remove("torus_square_profile");
    assert!(
        !serde_json::from_value::<Object>(legacy)
            .unwrap()
            .torus_square_profile
    );
}

#[test]
fn flat_terrain_plane_respects_range_and_sculpt_disables_fast_path() {
    let mut scene = Scene::blank();
    let renderer = Renderer::new(&scene, true);
    assert!(renderer.flat_terrain);
    assert_eq!(
        renderer.terrain_hit(Vec3(0.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0), 4.0),
        Some(3.0)
    );
    assert!(
        renderer
            .terrain_hit(Vec3(0.0, 3.0, 0.0), Vec3(0.0, -1.0, 0.0), 2.0)
            .is_none()
    );
    assert!(renderer.terrain_cache.get().is_none());
    scene.terrain.sculpt[100] = 1.0;
    assert!(!Renderer::new(&scene, true).flat_terrain);
}

#[test]
fn reusable_surface_patterns_change_terrain_and_water_renders() {
    let mut scene = Scene::blank();
    scene.terrain.preview_grid = false;
    scene.sky.haze = 0.0;
    scene.camera.y = 4.0;
    scene.camera.pitch = -25.0;
    let baseline = Renderer::new(&scene, false).rgb(64, 64);
    let mut material = crate::scene::SurfaceMaterial {
        color: [0.9, 0.1, 0.1],
        material: ObjectMaterial::default(),
    };
    material.material.pattern = TexturePattern::Checker;
    material.material.pattern_color = [0.1, 0.1, 0.9];
    scene.terrain_surface = Some(material.clone());
    let terrain = Renderer::new(&scene, false).rgb(64, 64);
    assert_ne!(baseline, terrain);
    scene.terrain.visible = false;
    scene.water.visible = true;
    scene.water.level = 0.0;
    let water_baseline = Renderer::new(&scene, false).rgb(64, 64);
    scene.water_surface = Some(material);
    assert_ne!(water_baseline, Renderer::new(&scene, false).rgb(64, 64));
}
