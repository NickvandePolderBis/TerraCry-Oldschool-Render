//! Generator regressions: deterministic recipes, finite bounds, coastlines,
//! erosion conservation and compact portable scene/material persistence.
use super::*;

#[test]
fn landforms_are_repeatable_bounded_and_have_closed_boundaries() {
    let n = TERRAIN_RESOLUTION;
    for kind in Landform::ALL {
        for seed in [0, 1, 42, u32::MAX] {
            let recipe = TerrainRecipe {
                kind,
                seed,
                ..Default::default()
            };
            let field = recipe.generate();
            assert_eq!(field.samples, recipe.generate().samples);
            assert_eq!(field.samples.len(), n * n);
            assert!(
                field
                    .samples
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            );
            assert!(field.samples.iter().any(|&v| v > 0.99));
            for i in 0..n {
                assert_eq!(field.at(i, 0), 0.0);
                assert_eq!(field.at(i, n - 1), 0.0);
                assert_eq!(field.at(0, i), 0.0);
                assert_eq!(field.at(n - 1, i), 0.0);
            }
            let other = TerrainRecipe {
                seed: seed.wrapping_add(1),
                ..recipe.clone()
            }
            .generate();
            assert_ne!(field.samples, other.samples);
        }
    }
}

#[test]
fn island_recipe_has_multiple_separated_land_masses() {
    let field = TerrainRecipe {
        kind: Landform::Islands,
        ..Default::default()
    }
    .generate();
    let n = TERRAIN_RESOLUTION;
    let mut visited = vec![false; n * n];
    let mut regions = 0;
    for start in 0..n * n {
        if visited[start] || field.samples[start] <= 0.18 {
            continue;
        }
        let mut stack = vec![start];
        visited[start] = true;
        let mut count = 0;
        while let Some(i) = stack.pop() {
            count += 1;
            let (x, z) = (i % n, i / n);
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (x, z) = (x as isize + dx, z as isize + dz);
                if x < 0 || z < 0 || x >= n as isize || z >= n as isize {
                    continue;
                }
                let j = z as usize * n + x as usize;
                if !visited[j] && field.samples[j] > 0.18 {
                    visited[j] = true;
                    stack.push(j);
                }
            }
        }
        if count > 10 {
            regions += 1;
        }
    }
    assert!(
        regions >= 3,
        "expected an archipelago, got {regions} regions"
    );
}

#[test]
fn thermal_relaxation_conserves_material_and_reduces_a_spike() {
    let n = TERRAIN_RESOLUTION;
    let mut samples = vec![0.0; n * n];
    samples[(n / 2) * n + n / 2] = 1.0;
    relax(&mut samples, 6);
    assert!((samples.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    assert!(samples[(n / 2) * n + n / 2] < 0.5);
    assert!(samples.iter().all(|v| *v >= 0.0));
}

#[test]
fn recipe_and_material_assets_round_trip_without_height_arrays() {
    use crate::{image_material::ImageMaterial, scene::Scene};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("mountain.terra");
    let recipe = TerrainRecipe {
        seed: 782,
        ..Default::default()
    };
    let mut object = recipe.object(TerrainSize::Large, [2.0, -0.5, 12.0]);
    object.rotation = [0.0, 31.0, 0.0];
    let image = ImageMaterial {
        width: 2,
        height: 1,
        pixels: vec![12, 34, 56, 78, 90, 123],
    };
    object.material.image = Some(image.clone());
    object.material.normal_map = Some(image.clone());
    object.material.roughness_map = Some(image.clone());
    object.material.height_map = Some(image);
    let mut scene = Scene::blank();
    scene.objects.push(object);
    scene.save(&path).unwrap();
    let restored = Scene::open(&path).unwrap();
    assert_eq!(scene, restored);
    assert_eq!(
        restored.objects[0]
            .terrain
            .as_ref()
            .unwrap()
            .generate()
            .samples,
        recipe.generate().samples
    );
    assert!(std::fs::metadata(&path).unwrap().len() < 12_000);
    for bad in [
        TerrainRecipe {
            version: 2,
            ..recipe.clone()
        },
        TerrainRecipe {
            roughness: f32::NAN,
            ..recipe.clone()
        },
        TerrainRecipe {
            erosion: 13,
            ..recipe
        },
    ] {
        scene.objects[0].terrain = Some(bad);
        assert!(scene.save(&path).is_err());
        assert_eq!(
            Scene::open(&path).unwrap(),
            restored,
            "invalid saves must preserve the file"
        );
    }
}
