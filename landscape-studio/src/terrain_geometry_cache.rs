//! Bounded, process-local reuse of immutable generated terrain geometry.
//!
//! Camera, transforms and material edits do not change local height samples.
//! Only version, landform, seed, roughness and erosion identify geometry. Each
//! cache retains at most 32 entries; active renderers keep their own Arc handles
//! even after eviction. Nothing here is serialized into scene documents.
use crate::scene::{Landform, TerrainRecipe};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[derive(PartialEq)]
struct GeometryKey {
    version: u8,
    kind: Landform,
    seed: u32,
    roughness: u32,
    erosion: u8,
}

pub(crate) struct TerrainGeometryCache<T> {
    entries: Mutex<VecDeque<(GeometryKey, Arc<T>)>>,
}

impl<T> TerrainGeometryCache<T> {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Mutex::new(VecDeque::new()),
        }
    }

    /// Keep a single build per key, including simultaneous preview/export use.
    pub(crate) fn get(&self, recipe: &TerrainRecipe, build: impl FnOnce() -> T) -> Arc<T> {
        let key = GeometryKey {
            version: recipe.version,
            kind: recipe.kind,
            seed: recipe.seed,
            roughness: recipe.roughness.to_bits(),
            erosion: recipe.erosion,
        };
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(index) = entries.iter().position(|(existing, _)| *existing == key) {
            let entry = entries.remove(index).unwrap();
            let value = Arc::clone(&entry.1);
            entries.push_back(entry);
            return value;
        }
        let value = Arc::new(build());
        if entries.len() == 32 {
            entries.pop_front();
        }
        entries.push_back((key, Arc::clone(&value)));
        value
    }
}

#[cfg(test)]
#[path = "../Testing/unit/terrain_geometry_cache.rs"]
mod tests;
