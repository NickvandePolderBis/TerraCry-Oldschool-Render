//! Regression checks for portable image maps and repeating negative coordinates.
use super::ImageMaterial;
#[test]
fn embedded_texture_roundtrip_and_repeat() {
    let image = ImageMaterial {
        width: 2,
        height: 1,
        pixels: vec![255, 0, 0, 0, 255, 0],
    };
    let json = serde_json::to_string(&image).unwrap();
    let restored: ImageMaterial = serde_json::from_str(&json).unwrap();
    assert!(restored.valid());
    assert_eq!(restored.sample(-0.25, 0.0), [0.0, 1.0, 0.0]);
    assert_eq!(restored.sample(1.25, 0.0), [1.0, 0.0, 0.0]);
}

#[test]
fn folder_import_is_complete_and_atomic() {
    let folder = tempfile::tempdir().unwrap();
    let mut material = crate::scene::ObjectMaterial::default();
    let original = material.clone();
    for suffix in ["albedo", "normal", "roughness"] {
        image::RgbImage::from_pixel(2, 2, image::Rgb([128, 128, 255]))
            .save(folder.path().join(format!("tiles_{suffix}.png")))
            .unwrap();
    }
    assert!(super::load_folder(folder.path(), &mut material).is_err());
    assert_eq!(material, original);
    image::RgbImage::from_pixel(2, 2, image::Rgb([128, 128, 128]))
        .save(folder.path().join("tiles_displacement.png"))
        .unwrap();
    super::load_folder(folder.path(), &mut material).unwrap();
    assert!(
        material.image.is_some()
            && material.normal_map.is_some()
            && material.roughness_map.is_some()
            && material.height_map.is_some()
    );
    let imported = material.clone();
    std::fs::copy(
        folder.path().join("tiles_albedo.png"),
        folder.path().join("other_albedo.png"),
    )
    .unwrap();
    assert!(super::load_folder(folder.path(), &mut material).is_err());
    assert_eq!(material, imported);
}
