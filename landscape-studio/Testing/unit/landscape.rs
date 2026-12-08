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
        Renderer::new(&scene, false).light_visibility(Vec3(0.0, 0.0, 0.0), Vec3(0.0, 1.0, 0.0));
    assert!((visibility - 0.4).abs() < 0.0001);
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
