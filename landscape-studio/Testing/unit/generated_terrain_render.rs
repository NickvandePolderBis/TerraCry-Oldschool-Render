//! Generated terrain ray, transform, material and visual export regressions.
//! The brute-force cell oracle validates the quadtree independently of traversal.
use super::*;
use crate::{
    landscape::Renderer,
    scene::{Landform, Scene, TerrainSize},
};

#[test]
fn cached_mesh_matches_uncached_render_exactly() {
    let scene = sample_scene(Landform::Mountain);
    for preview in [true, false] {
        let cached = Renderer::new(&scene, preview).rgb(64, 48);
        let reference = Renderer::new(&scene, preview);
        for (index, object) in scene.objects.iter().enumerate() {
            if let Some(recipe) = &object.terrain {
                assert!(
                    reference.generated_meshes[index]
                        .set(std::sync::Arc::new(TerrainMesh::new(recipe)))
                        .is_ok()
                );
            }
        }
        assert_eq!(cached, reference.rgb(64, 48));
    }
}

#[test]
#[ignore = "manual five-mountain geometry rebuild benchmark"]
fn benchmark_five_mountain_geometry_reuse() {
    let recipes: Vec<_> = [33, 42, 93, 17, 39]
        .into_iter()
        .map(|seed| TerrainRecipe {
            seed,
            roughness: 0.63,
            erosion: 5,
            ..Default::default()
        })
        .collect();
    let start = std::time::Instant::now();
    for _ in 0..20 {
        for recipe in &recipes {
            std::hint::black_box(recipe.generate());
        }
    }
    let uncached = start.elapsed();
    for recipe in &recipes {
        std::hint::black_box(recipe.cached_heightfield());
    }
    let start = std::time::Instant::now();
    for _ in 0..20 {
        for recipe in &recipes {
            std::hint::black_box(recipe.cached_heightfield());
        }
    }
    eprintln!(
        "100 heightfield requests: rebuild {uncached:?}, warm cache {:?}",
        start.elapsed()
    );
    let start = std::time::Instant::now();
    for _ in 0..20 {
        for recipe in &recipes {
            std::hint::black_box(TerrainMesh::new(recipe));
        }
    }
    let uncached = start.elapsed();
    for recipe in &recipes {
        std::hint::black_box(TerrainMesh::cached(recipe));
    }
    let start = std::time::Instant::now();
    for _ in 0..20 {
        for recipe in &recipes {
            std::hint::black_box(TerrainMesh::cached(recipe));
        }
    }
    eprintln!(
        "100 mesh requests: rebuild {uncached:?}, warm cache {:?}",
        start.elapsed()
    );
}

#[test]
fn quadtree_matches_all_cells_for_vertical_grazing_and_inside_rays() {
    let recipe = TerrainRecipe::default();
    let mesh = TerrainMesh::new(&recipe);
    let mut object = recipe.object(TerrainSize::Medium, [0.0; 3]);
    object.scale = [1.0; 3];
    let transform = ObjectTransform::new(&object);
    for (origin, ray) in [
        (Vec3(0.13, 2.0, -0.27), Vec3(0.0, -1.0, 0.0)),
        (Vec3(-2.0, 0.25, 0.13), Vec3(1.0, -0.02, 0.0).normalized()),
        (Vec3(0.0, 0.15, 0.0), Vec3(0.7, 0.05, 1.0).normalized()),
        (Vec3(0.0, 2.0, 0.0), Vec3(0.0, -1.0, 0.0)),
        (Vec3(-2.0, 1.5, -2.0), Vec3(1.0, -0.3, 1.0).normalized()),
        (Vec3(2.0, 2.0, 0.0), Vec3(0.0, -1.0, 0.0)),
    ] {
        let (mut nearest, mut reference) = (20.0, None);
        for z in 0..TERRAIN_RESOLUTION - 1 {
            for x in 0..TERRAIN_RESOLUTION - 1 {
                mesh.cell_hit(x, z, origin, ray, &mut nearest, &mut reference);
            }
        }
        let accelerated = mesh.intersect(transform, origin, ray, 20.0);
        assert_eq!(accelerated.is_some(), reference.is_some());
        if let (Some((actual, _)), Some((expected, _))) = (accelerated, reference) {
            assert!((actual - expected).abs() < 2e-4, "{actual} vs {expected}");
        }
    }
    let (t, normal) = mesh
        .intersect(transform, Vec3(0.0, -1.0, 0.0), Vec3(0.0, 1.0, 0.0), 20.0)
        .unwrap();
    assert!((t - 1.0).abs() < 1e-5 && normal.1 < -0.99);
}

#[test]
fn transformed_landform_is_pickable_and_keeps_world_ray_distance() {
    let recipe = TerrainRecipe::default();
    let mut object = recipe.object(TerrainSize::Medium, [3.0, 1.0, 5.0]);
    object.rotation = [14.0, 31.0, -8.0];
    let transform = ObjectTransform::new(&object);
    let height = recipe.generate().sample(0.11, -0.23);
    let point = transform.position([0.11, height, -0.23]);
    let direction = transform.axes[1] * -1.0;
    let mut scene = Scene::blank();
    scene.terrain.visible = false;
    scene.objects.push(object);
    let renderer = Renderer::new(&scene, false);
    let (index, t, normal) = renderer
        .closest_object(point - direction * 20.0, direction, 30.0)
        .unwrap();
    assert_eq!(index, 0);
    assert!((t - 20.0).abs() < 0.001);
    assert!(normal.dot(transform.axes[1]) > 0.0);
    assert!(
        renderer
            .closest_object(point - direction * 20.0, direction, 19.0)
            .is_none()
    );
    let blocked = renderer.object_transmission(point - direction * 20.0, direction, 30.0);
    assert_eq!(blocked.components(), [0.0; 3]);
}

#[test]
fn materials_and_layers_change_landform_pixels_in_both_render_modes() {
    let mut scene = sample_scene(Landform::Mountain);
    for preview in [false, true] {
        let baseline = Renderer::new(&scene, preview).rgb(96, 72);
        let recipe = scene.objects[0].terrain.as_mut().unwrap();
        recipe.layer_colors = false;
        scene.objects[0].color = [0.8, 0.1, 0.1];
        let colored = Renderer::new(&scene, preview).rgb(96, 72);
        assert_ne!(baseline, colored);
        scene.objects[0].material.image = Some(crate::image_material::ImageMaterial {
            width: 1,
            height: 1,
            pixels: vec![30, 60, 220],
        });
        assert_ne!(colored, Renderer::new(&scene, preview).rgb(96, 72));
        scene = sample_scene(Landform::Mountain);
    }
}

fn sample_scene(kind: Landform) -> Scene {
    let mut scene = Scene::blank();
    scene.terrain.base = 0.0;
    scene.terrain.preview_grid = false;
    scene.materials.grass = [0.24, 0.28, 0.18];
    scene.camera.x = 18.0;
    scene.camera.y = 14.0;
    scene.camera.z = -24.0;
    scene.camera.yaw = -31.0;
    scene.camera.pitch = -19.0;
    scene.sky.haze = 0.008;
    scene.sky.sun_elevation = 40.0;
    scene.sky.sun_azimuth = -120.0;
    scene.sky.diffuse_fill = 0.12;
    scene.width = 480;
    scene.height = 360;
    scene.ray_depth = 3;
    let recipe = TerrainRecipe {
        kind,
        seed: 17,
        ..Default::default()
    };
    scene
        .objects
        .push(recipe.object(TerrainSize::Large, [0.0, 0.0, 6.0]));
    if kind == Landform::Islands {
        scene.camera.x = 10.0;
        scene.camera.y = 12.0;
        scene.camera.z = -16.0;
        scene.camera.yaw = -25.0;
        scene.camera.pitch = -27.0;
        scene.water.visible = true;
        scene.water.level = scene.objects[0].scale[1] * 0.18;
        scene.water.ripple = 0.35;
        scene.water.color = [0.06, 0.20, 0.23];
    }
    scene
}

#[test]
#[ignore = "set TERRACRY_TERRAIN_EXAMPLES to export terrain PNGs and scene files"]
fn export_generated_terrain_examples() {
    let folder = std::path::PathBuf::from(
        std::env::var_os("TERRACRY_TERRAIN_EXAMPLES").expect("output directory"),
    );
    std::fs::create_dir_all(&folder).unwrap();
    for (name, kind) in [
        ("mountain", Landform::Mountain),
        ("hills", Landform::Hills),
        ("islands", Landform::Islands),
    ] {
        let scene = sample_scene(kind);
        let now = std::time::Instant::now();
        let rgb = Renderer::new(&scene, false).rgb(scene.width, scene.height);
        image::save_buffer(
            folder.join(format!("{name}.png")),
            &rgb,
            scene.width,
            scene.height,
            image::ColorType::Rgb8,
        )
        .unwrap();
        scene.save(&folder.join(format!("{name}.terra"))).unwrap();
        eprintln!("{name}: {:?}", now.elapsed());
    }
}
