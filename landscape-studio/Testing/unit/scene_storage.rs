//! Scene storage regression tests and an opt-in lossless file migration helper.
//!
//! Cover legacy input, sculpt preservation, shared PNG assets across all material
//! targets/channels, malformed documents and exact renderer output after reload.
//! Migration writes only the explicitly supplied output path after verification.
use super::*;
use crate::{image_material::ImageMaterial, landscape::Renderer};
use serde_json::{Value, json};

fn textured_scene() -> Scene {
    let image = ImageMaterial {
        width: 16,
        height: 8,
        pixels: (0..16 * 8 * 3).map(|i| (i * 71) as u8).collect(),
    };
    let mut scene = Scene::blank();
    scene.terrain.brush(0.0, 7.0, 4.0, 2.0);
    scene.terrain.sculpt[0] = -0.0;
    scene.terrain.sculpt[1] = -24.0;
    scene.terrain.sculpt[2] = 24.0;
    let mut object = Object::new(Shape::Sphere, [0.0, 2.0, 8.0]);
    object.material.image = Some(image.clone());
    object.material.normal_map = Some(image.clone());
    object.material.roughness_map = Some(image.clone());
    object.material.height_map = Some(image);
    let surface = SurfaceMaterial {
        color: object.color,
        material: object.material.clone(),
    };
    scene.objects = vec![object.clone(), object];
    scene.terrain_surface = Some(surface.clone());
    scene.water_surface = Some(surface);
    scene
}

#[test]
fn shared_textures_and_sculpt_round_trip_without_render_changes() {
    let scene = textured_scene();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("shared.terra");
    scene.save(&path).unwrap();
    let document: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(document["version"], 2);
    assert_eq!(document["textures"].as_array().unwrap().len(), 1);
    assert_eq!(document["texture_bindings"].as_array().unwrap().len(), 16);
    let mut restored = Scene::open(&path).unwrap();
    assert_eq!(scene, restored);
    assert_eq!(
        scene
            .terrain
            .sculpt
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>(),
        restored
            .terrain
            .sculpt
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    );
    for preview in [true, false] {
        assert_eq!(
            Renderer::new(&scene, preview).rgb(32, 24),
            Renderer::new(&restored, preview).rgb(32, 24)
        );
    }
    restored.objects[0].material.image.as_mut().unwrap().pixels[0] ^= 255;
    assert_eq!(
        restored.objects[1], scene.objects[1],
        "deduplication must not link future edits"
    );
}

#[test]
fn legacy_arrays_and_missing_sculpt_remain_readable() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("legacy.terra");
    let scene = textured_scene();
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({"version": 1, "scene": scene})).unwrap(),
    )
    .unwrap();
    assert_eq!(Scene::open(&path).unwrap(), scene);
    let blank = Scene::blank();
    blank.save(&path).unwrap();
    let mut document: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(document["scene"]["terrain"].get("sculpt").is_none());
    assert_eq!(Scene::open(&path).unwrap(), blank);
    document["version"] = json!(1);
    document["scene"]["terrain"]["sculpt"] = json!(vec![0.0; GRID_SIZE * GRID_SIZE]);
    std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    assert_eq!(Scene::open(&path).unwrap(), blank);
}

#[test]
fn storage_rejects_bad_assets_references_versions_and_sculpt() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("invalid.terra");
    textured_scene().save(&path).unwrap();
    let valid: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let cases = [
        ("/version", json!(99)),
        ("/version", json!(1)),
        ("/textures/0/png_base64", json!("invalid base64!")),
        ("/textures/0/png_base64", json!("AAAA")),
        ("/texture_bindings/0/texture", json!(99)),
        ("/texture_bindings/0/target/index", json!(99)),
        ("/texture_bindings/0/channel", json!("unknown")),
        ("/scene/terrain/sculpt", json!([0.0])),
        ("/scene/terrain/sculpt/0", json!(25.0)),
        ("/scene/terrain_surface", Value::Null),
        ("/texture_bindings", json!([])),
    ];
    for (pointer, value) in cases {
        let mut document = valid.clone();
        *document.pointer_mut(pointer).unwrap() = value;
        std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        assert!(Scene::open(&path).is_err(), "accepted invalid {pointer}");
    }
    let mut duplicate = valid.clone();
    duplicate["texture_bindings"]
        .as_array_mut()
        .unwrap()
        .push(valid["texture_bindings"][0].clone());
    std::fs::write(&path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
    assert!(Scene::open(&path).is_err());
    let bytes = serde_json::to_vec(&valid).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 10]).unwrap();
    assert!(Scene::open(&path).is_err());
}

#[test]
fn png_dimensions_are_checked_before_pixel_allocation() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use image::ImageEncoder;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("oversized.terra");
    textured_scene().save(&path).unwrap();
    let mut document: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(&vec![0; 513 * 3], 513, 1, image::ExtendedColorType::Rgb8)
        .unwrap();
    document["textures"][0]["png_base64"] = json!(STANDARD.encode(bytes));
    std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    assert!(Scene::open(&path).is_err());
}

/// Explicit migration helper: validate a temporary round trip before publishing.
#[test]
#[ignore = "set TERRACRY_SCENE_INPUT and TERRACRY_SCENE_OUTPUT to migrate a file"]
fn compact_scene_file() {
    let input =
        std::path::PathBuf::from(std::env::var_os("TERRACRY_SCENE_INPUT").expect("input path"));
    let output =
        std::path::PathBuf::from(std::env::var_os("TERRACRY_SCENE_OUTPUT").expect("output path"));
    let scene = Scene::open(&input).unwrap();
    let temporary = tempfile::tempdir().unwrap();
    let candidate = temporary.path().join("candidate.terra");
    scene.save(&candidate).unwrap();
    let restored = Scene::open(&candidate).unwrap();
    assert_eq!(scene, restored);
    for preview in [true, false] {
        assert_eq!(
            Renderer::new(&scene, preview).rgb(64, 48),
            Renderer::new(&restored, preview).rgb(64, 48)
        );
    }
    let before = std::fs::metadata(&input).unwrap().len();
    scene.save(&output).unwrap();
    assert_eq!(Scene::open(&output).unwrap(), scene);
    eprintln!(
        "Verified migration: {before} -> {} bytes",
        std::fs::metadata(&output).unwrap().len()
    );
}
