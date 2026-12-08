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
