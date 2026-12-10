//! Application preferences and hand-editable factory defaults.
//!
//! Load settings.defaults.json beside the executable when present, otherwise use
//! the project copy. Embedded defaults keep packaged builds usable without that
//! file. Invalid external files report an error rather than silently accepting
//! unusable values. UI changes are session-local; Restore defaults reloads disk.
use serde::Deserialize;
use std::path::PathBuf;

pub const MIN_DISTANCE: f32 = 50.0;
pub const MAX_DISTANCE: f32 = 2000.0;
const DEFAULTS: &str = include_str!("../settings.defaults.json");

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AppTheme {
    Green,
    Blue,
    Amber,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppSettings {
    pub render_distance: f32,
    pub theme: AppTheme,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self::parse(DEFAULTS).expect("bundled settings defaults must be valid")
    }
}

impl AppSettings {
    pub fn parse(json: &str) -> Result<Self, String> {
        let settings: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if !settings.render_distance.is_finite()
            || !(MIN_DISTANCE..=MAX_DISTANCE).contains(&settings.render_distance)
        {
            return Err(format!(
                "render_distance must be between {MIN_DISTANCE} and {MAX_DISTANCE}"
            ));
        }
        Ok(settings)
    }

    pub fn defaults_path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            let path = exe.with_file_name("settings.defaults.json");
            if path.exists() {
                return path;
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("settings.defaults.json")
    }

    pub fn load() -> Result<Self, String> {
        let path = Self::defaults_path();
        match std::fs::read_to_string(&path) {
            Ok(json) => Self::parse(&json).map_err(|error| format!("{}: {error}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }
}

#[cfg(test)]
#[path = "../Testing/unit/app_settings.rs"]
mod tests;
