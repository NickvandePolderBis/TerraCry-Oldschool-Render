//! Tests for material file behavior.

use super::*;
use crate::scene::Shape;

#[test]
fn round_trip_and_reject_invalid_values() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.mat");
    let mut scene = Scene::default();
    scene
        .objects
        .push(Object::new(Shape::Sphere, [1.0, 2.0, 3.0]));
    crate::material_presets::apply(&mut scene.objects[0], "Water");
    save(&path, &scene, &scene.objects[0]).unwrap();
    assert_eq!(load(&path, &scene, 0).unwrap(), scene.objects[0]);
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("0.8", "8.0");
    std::fs::write(&path, text).unwrap();
    assert!(load(&path, &scene, 0).is_err());
}

#[test]
fn reusable_surface_material_round_trips_between_surfaces_and_objects() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("shared.mat");
    let scene = Scene::default();
    let mut surface = SurfaceMaterial {
        color: [0.2, 0.4, 0.6],
        material: ObjectMaterial::default(),
    };
    surface.material.pattern = crate::scene::TexturePattern::Checker;
    surface.material.reflection = 0.6;
    save_surface(&path, &scene, &surface).unwrap();
    let loaded = load_surface(&path, &scene).unwrap();
    assert_eq!(loaded, surface);
    let mut target = scene.clone();
    target.terrain_surface = Some(loaded.clone());
    target.water_surface = Some(loaded.clone());
    target.objects.push(Object::new(Shape::Sphere, [0.0; 3]));
    let object = load(&path, &target, 0).unwrap();
    assert_eq!(object.material, surface.material);
    assert_eq!(object.color, surface.color);
    let scene_file = folder.path().join("surfaces.terra");
    target.save(&scene_file).unwrap();
    assert_eq!(Scene::open(&scene_file).unwrap(), target);
    surface.material.pattern_scale = -1.0;
    assert!(save_surface(&path, &scene, &surface).is_err());
}
