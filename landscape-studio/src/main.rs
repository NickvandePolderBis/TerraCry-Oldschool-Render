//! TerraCry entry point. Launches the editor with its embedded window icon,
//! or renders a scene to BMP when called with command-line arguments.
mod app_settings;
mod bitmap;
mod editor;
mod file_output;
mod image_material;
mod landscape;
mod launch;
mod material_file;
mod material_presets;
mod render_style;
mod scene;
mod scene_templates;
mod terrain_geometry_cache;

use eframe::egui;
use scene::Scene;
use std::{env, error::Error};

fn main() -> Result<(), Box<dyn Error>> {
    let command = launch::LaunchCommand::parse(env::args_os().skip(1).collect())?;
    if let launch::LaunchCommand::Editor(mode) = command {
        let icon =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/terracry-icon.png"))?;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title(if mode.is_admin() {
                    "TerraCry — Admin"
                } else {
                    "TerraCry"
                })
                .with_icon(icon)
                .with_inner_size([1210.0, 760.0])
                .with_min_inner_size([860.0, 580.0]),
            ..Default::default()
        };
        eframe::run_native(
            "TerraCry",
            options,
            Box::new(move |cc| Ok(Box::new(editor::Editor::with_mode(&cc.egui_ctx, mode)))),
        )?;
        return Ok(());
    }

    let (scene, output) = match command {
        launch::LaunchCommand::Help => {
            println!("{}", launch::USAGE);
            return Ok(());
        }
        launch::LaunchCommand::Render { input, output } => {
            let scene = match input {
                Some(input) => Scene::open(&input)?,
                None => Scene::default(),
            };
            (scene, output)
        }
        launch::LaunchCommand::Editor(_) => unreachable!("editor handled above"),
    };
    let (width, height) = (scene.width, scene.height);
    bitmap::render(&scene, &output)?;
    println!("Rendered {} × {} to {}", width, height, output.display());
    Ok(())
}
