//! File-backed starter scene catalog.
//!
//! Discover editable scene templates beside the executable (or in the source
//! tree during development). The gallery uses sibling PNGs when available and
//! renders missing previews in the background. Opening creates an unsaved copy.
use crate::scene::Scene;
use std::{
    io,
    path::{Path, PathBuf},
};

pub const TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "Alpine Mirror",
        "Snow-streaked peaks, a rocky shoreline and cool lake reflections.",
        "alpine-mirror.template.terra",
    ),
    (
        "Ember Ridges",
        "Overlapping sandstone ridges in low amber light.",
        "ember-ridges.template.terra",
    ),
    (
        "Chrome Tide",
        "Three silver spheres mirror a rose sky and distant headlands.",
        "chrome-tide.template.terra",
    ),
    (
        "Jade Archipelago",
        "Green rocky islands and winding turquoise channels.",
        "jade-archipelago.template.terra",
    ),
    (
        "Violet Sentinel",
        "A solitary bronze monolith against a violet sunset.",
        "violet-sentinel.template.terra",
    ),
    (
        "Tidal Monument",
        "Stepping stones lead to a golden ring rising from the sea.",
        "tidal-monument.template.terra",
    ),
];

/// A scene and its optional curated gallery description.
#[derive(Clone, Debug)]
pub struct Template {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// List scene files in a directory in a stable, case-insensitive name order.
pub fn discover_in(folder: &Path) -> io::Result<Vec<Template>> {
    let mut templates = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let filename = entry.file_name();
        let Some(filename) = filename.to_str() else {
            continue;
        };
        let Some(stem) = filename.strip_suffix(".template.terra") else {
            continue;
        };
        let curated = TEMPLATES.iter().find(|(_, _, file)| *file == filename);
        let name = curated
            .map(|(name, _, _)| (*name).to_owned())
            .unwrap_or_else(|| {
                stem.split(['-', '_'])
                    .filter(|word| !word.is_empty())
                    .map(|word| {
                        let mut chars = word.chars();
                        chars
                            .next()
                            .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            });
        templates.push(Template {
            name,
            description: curated
                .map(|(_, description, _)| *description)
                .unwrap_or("Editable template scene.")
                .to_owned(),
            path: entry.path(),
        });
    }
    templates.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(templates)
}

/// Prefer the distribution's assets; debug builds can use the project folder.
pub fn discover() -> io::Result<Vec<Template>> {
    let executable = std::env::current_exe()?;
    let folder = executable
        .parent()
        .ok_or_else(|| io::Error::other("Executable directory unavailable"))?
        .join("landscape");
    if folder.is_dir() {
        return discover_in(&folder);
    }
    if cfg!(debug_assertions) {
        return discover_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("landscape"));
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("Template folder not found: {}", folder.display()),
    ))
}

/// Resolve templates beside the executable so release folders are portable.
/// Development builds also support Cargo's target directory layout.
pub fn build(id: usize) -> io::Result<Scene> {
    Scene::open(&path(id)?)
}

/// Share scene/thumbnail resolution so installed and development assets match.
pub fn path(id: usize) -> io::Result<PathBuf> {
    let (_, _, filename) = TEMPLATES
        .get(id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown scene template"))?;
    let executable = std::env::current_exe()?;
    let folder = executable
        .parent()
        .ok_or_else(|| io::Error::other("Executable directory unavailable"))?;
    let installed = folder.join("landscape").join(filename);
    if installed.exists() {
        return Ok(installed);
    }
    // Cargo places debug and release executables in target/, outside the source tree.
    let development = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("landscape")
        .join(filename);
    if cfg!(debug_assertions) && development.exists() {
        return Ok(development);
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "Template not found: {}. Keep the landscape folder beside the executable.",
            installed.display()
        ),
    ))
}
