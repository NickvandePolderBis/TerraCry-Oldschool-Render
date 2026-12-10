//! Verify conservative bounds against actual heights and compare accelerated
//! renders with the original marcher at preview and export resolutions.
use super::*;
use crate::scene::Scene;

#[test]
fn bounds_enclose_mixed_hills_sculpt_and_procedural_heights() {
    for detail in TerrainDetail::ALL {
        let mut scene = Scene::default();
        scene.terrain.detail = detail;
        scene.terrain.hills[0].height = -4.0;
        scene.terrain.sculpt[100] = 3.0;
        for preview in [false, true] {
            let renderer = Renderer::new(&scene, preview);
            for k in -4..6 {
                let a = Vec3(k as f32 * 7.1, 0.0, k as f32 * 4.3);
                let b = a + Vec3(12.0, 0.0, 13.0);
                let (low, high) = renderer.terrain_rectangle_bounds(a, b);
                for x in 0..20 {
                    for z in 0..20 {
                        let height =
                            renderer.terrain_height(a.0 + x as f32 * 0.6, a.2 + z as f32 * 0.65);
                        assert!((low..=high).contains(&height));
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "manual full-resolution speed and image comparison"]
fn compare_terrain_acceleration() {
    for id in [3, 4, 13, 14, 15] {
        let scene = crate::scene_templates::build(id).unwrap();
        for (preview, width, height) in [(true, 520, 390), (false, 1040, 780)] {
            let mut reference = Renderer::new(&scene, preview);
            reference.terrain_interval_skip = false;
            let start = std::time::Instant::now();
            let before = reference.rgb(width, height);
            let baseline = start.elapsed();
            let start = std::time::Instant::now();
            let after = Renderer::new(&scene, preview).rgb(width, height);
            let elapsed = start.elapsed();
            let max_error = before
                .iter()
                .zip(&after)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            let mean = before
                .iter()
                .zip(&after)
                .map(|(a, b)| f64::from(a.abs_diff(*b)))
                .sum::<f64>()
                / before.len() as f64;
            println!(
                "template {id} preview={preview} {width}x{height}: {baseline:?} -> {elapsed:?}; max byte error={max_error}, mean={mean:.5}"
            );
            let changed = before
                .as_chunks::<3>()
                .0
                .iter()
                .zip(after.as_chunks::<3>().0.iter())
                .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 8))
                .count();
            println!(
                "pixels with channel difference >8: {changed}/{}",
                width * height
            );
            if let Some(folder) = std::env::var_os("TERRACRY_ACCELERATION_IMAGES") {
                let folder = std::path::PathBuf::from(folder);
                std::fs::create_dir_all(&folder).unwrap();
                for (suffix, pixels) in [("before", &before), ("after", &after)] {
                    image::save_buffer(
                        folder.join(format!("{id}-{preview}-{suffix}.png")),
                        pixels,
                        width,
                        height,
                        image::ColorType::Rgb8,
                    )
                    .unwrap();
                }
            }
            assert!(mean < 0.1, "image changed excessively");
        }
    }
}
