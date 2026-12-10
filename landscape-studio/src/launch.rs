//! Launch commands and session-local application privileges.
//!
//! `--admin` opens the editor with extra application tools. This is a feature
//! gate, not authentication or operating-system elevation. Keep the mode out of
//! scene files and saved preferences, and pass it explicitly to feature owners.
//! Parsing is independent of the GUI so invalid launches cannot render files.
use std::{ffi::OsString, path::PathBuf};

pub const USAGE: &str = "Usage: terracry [--admin]\n       terracry output.bmp\n       terracry --render scene.json output.bmp\n       terracry --help\n\n--admin enables application admin tools for this editor session.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppMode {
    #[default]
    Standard,
    Admin,
}

impl AppMode {
    /// Gate admin controls and the operations behind them with the same check.
    pub fn is_admin(self) -> bool {
        self == Self::Admin
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LaunchCommand {
    Editor(AppMode),
    Help,
    Render {
        input: Option<PathBuf>,
        output: PathBuf,
    },
}

impl LaunchCommand {
    /// Preserve native paths while rejecting unknown or mixed editor/render flags.
    pub fn parse(args: Vec<OsString>) -> Result<Self, String> {
        match args.as_slice() {
            [] => Ok(Self::Editor(AppMode::Standard)),
            [flag] if flag == "--admin" => Ok(Self::Editor(AppMode::Admin)),
            [flag] if flag == "--help" => Ok(Self::Help),
            [output] if !output.to_string_lossy().starts_with('-') => Ok(Self::Render {
                input: None,
                output: output.into(),
            }),
            [flag, input, output] if flag == "--render" => Ok(Self::Render {
                input: Some(input.into()),
                output: output.into(),
            }),
            _ => Err(format!("Invalid launch arguments.\n{USAGE}")),
        }
    }
}

#[cfg(test)]
#[path = "../Testing/unit/launch.rs"]
mod tests;
