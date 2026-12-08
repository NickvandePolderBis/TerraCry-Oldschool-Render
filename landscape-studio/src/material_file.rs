//! Versioned Landscape Studio material files (`.mat`).
//!
//! Files are JSON documents containing an object's diffuse color and all its
//! material settings. Loading validates the resulting scene before modifying the
//! selected object; saving uses the same atomic writer as scene documents.
use crate::{
    file_output,
    scene::{Object, ObjectMaterial, Scene},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MaterialFile {
    format: String,
    version: u32,
    color: [f32; 3],
    material: ObjectMaterial,
}

pub fn save(path: &Path, scene: &Scene, object: &Object) -> io::Result<()> {
    scene.validate()?;
    let document = MaterialFile {
        format: "landscape-studio-material".into(),
        version: 1,
        color: object.color,
        material: object.material.clone(),
    };
    file_output::write(path, |out| {
        serde_json::to_writer_pretty(out, &document).map_err(io::Error::other)
    })
}

pub fn load(path: &Path, scene: &Scene, index: usize) -> io::Result<Object> {
    let doc: MaterialFile = serde_json::from_reader(BufReader::new(File::open(path)?))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if doc.format != "landscape-studio-material" || doc.version != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unsupported material file format or version",
        ));
    }
    let mut candidate = scene.clone();
    let object = candidate
        .objects
        .get_mut(index)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Object no longer exists"))?;
    object.color = doc.color;
    object.material = doc.material;
    candidate.validate()?;
    Ok(candidate.objects[index].clone())
}

#[cfg(test)]
#[path = "../Testing/unit/material_file.rs"]
mod tests;
