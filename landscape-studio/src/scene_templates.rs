//! File-backed starter scene catalog.
//!
//! Template files in the landscape directory are versioned .terra documents.
//! Opening creates an unsaved copy; edits to these files affect the next opening.
use crate::scene::Scene;
use std::{io, path::Path};

pub const TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "Mountain Lake",
        "A reflective lake framed by distant hills.",
        "mountain-lake.template.terra",
    ),
    (
        "Desert Sunset",
        "Warm dunes, haze and an evening sky.",
        "desert-sunset.template.terra",
    ),
    (
        "Orbs in Water",
        "Reflective orbs in a water landscape.",
        "orbs-in-water.template.terra",
    ),
    (
        "Amethyst Lagoon",
        "Purple dusk, dark monoliths and blue islands.",
        "amethyst-lagoon.template.terra",
    ),
    (
        "Golden Canyon",
        "Golden pillars between rugged canyon walls.",
        "golden-canyon.template.terra",
    ),
    (
        "Mirror Court",
        "Pastel skies and polished objects over still water.",
        "mirror-court.template.terra",
    ),
];

/// Resolve templates beside the executable so release folders are portable.
/// Development builds also support Cargo's target directory layout.
pub fn build(id: usize) -> io::Result<Scene> {
    let (_, _, filename) = TEMPLATES
        .get(id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown scene template"))?;
    let executable = std::env::current_exe()?;
    let folder = executable
        .parent()
        .ok_or_else(|| io::Error::other("Executable directory unavailable"))?;
    let installed = folder.join("landscape").join(filename);
    if installed.exists() {
        return Scene::open(&installed);
    }
    // Cargo places debug and release executables in target/, outside the source tree.
    let development = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("landscape")
        .join(filename);
    if cfg!(debug_assertions) && development.exists() {
        return Scene::open(&development);
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "Template not found: {}. Keep the landscape folder beside the executable.",
            installed.display()
        ),
    ))
}
