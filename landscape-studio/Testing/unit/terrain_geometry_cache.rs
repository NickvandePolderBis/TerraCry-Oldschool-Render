//! Cache correctness, eviction and concurrent reuse regressions.
use super::*;

#[test]
fn material_changes_reuse_geometry_but_each_geometry_input_invalidates() {
    let cache = TerrainGeometryCache::new();
    let recipe = TerrainRecipe::default();
    let original = cache.get(&recipe, || 1);
    let mut colored = recipe.clone();
    colored.snowline = 0.3;
    colored.layer_colors = false;
    colored.rock_color = [1.0; 3];
    colored.snow_color = [0.0; 3];
    colored.shore_color = [0.5; 3];
    assert!(Arc::ptr_eq(
        &original,
        &cache.get(&colored, || panic!("rebuilt"))
    ));
    for field in 0..5 {
        let mut changed = recipe.clone();
        match field {
            0 => changed.version += 1,
            1 => changed.kind = Landform::Hills,
            2 => changed.seed += 1,
            3 => changed.roughness = 0.7,
            _ => changed.erosion += 1,
        }
        assert!(!Arc::ptr_eq(&original, &cache.get(&changed, || 2)));
    }
    assert!(Arc::ptr_eq(
        &original,
        &cache.get(&recipe, || panic!("undo rebuilt"))
    ));
}

#[test]
fn eviction_is_bounded_and_does_not_invalidate_active_handles() {
    let cache = TerrainGeometryCache::new();
    let mut recipe = TerrainRecipe::default();
    recipe.seed = 0;
    let active = cache.get(&recipe, || 42);
    for seed in 1..=32 {
        recipe.seed = seed;
        cache.get(&recipe, || seed);
    }
    assert_eq!(cache.entries.lock().unwrap().len(), 32);
    assert_eq!(*active, 42);
    recipe.seed = 0;
    assert!(!Arc::ptr_eq(&active, &cache.get(&recipe, || 42)));
}

#[test]
fn concurrent_workers_build_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cache = TerrainGeometryCache::new();
    let builds = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                cache.get(&TerrainRecipe::default(), || {
                    builds.fetch_add(1, Ordering::SeqCst)
                });
            });
        }
    });
    assert_eq!(builds.load(Ordering::SeqCst), 1);
}
