//! Tests for material presets behavior.

use super::*;
use crate::scene::Shape;

#[test]
fn presets_preserve_geometry_and_round_trip() {
    for name in PRESETS {
        let mut object = Object::new(Shape::Box, [1.0, 2.0, 3.0]);
        let position = object.position;
        apply(&mut object, name);
        assert_eq!(object.position, position);
        let encoded = serde_json::to_string(&object).unwrap();
        assert_eq!(serde_json::from_str::<Object>(&encoded).unwrap(), object);
    }
}

#[test]
fn switching_presets_replaces_previous_material_completely() {
    for &previous in PRESETS {
        for &next in PRESETS {
            let mut switched = Object::new(Shape::Sphere, [0.0; 3]);
            apply(&mut switched, previous);
            switched.material.scale_with_object = false;
            apply(&mut switched, next);
            let mut fresh = Object::new(Shape::Sphere, [0.0; 3]);
            apply(&mut fresh, next);
            assert_eq!(switched, fresh, "{previous} -> {next}");
        }
    }
    let mut grass = Object::new(Shape::Sphere, [0.0; 3]);
    apply(&mut grass, "Marble white");
    apply(&mut grass, "Grass");
    assert_eq!(grass.material.pattern, TexturePattern::Solid);
}
