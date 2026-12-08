//! TerraCry entry point. Launches the editor with its embedded window icon,
//! or renders a scene to BMP when called with command-line arguments.
mod bitmap;
mod editor;
mod file_output;
mod image_material;
mod landscape;
mod material_file;
mod material_presets;
mod render_style;
mod scene;
mod scene_templates;

use eframe::egui;
use scene::Scene;
use std::{env, error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() {
        let icon =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/terracry-icon.png"))?;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_inner_size([1210.0, 760.0])
                .with_min_inner_size([860.0, 580.0]),
            ..Default::default()
        };
        eframe::run_native(
            "TerraCry",
            options,
            Box::new(|cc| Ok(Box::new(editor::Editor::new(&cc.egui_ctx)))),
        )?;
        return Ok(());
    }

    if args.len() == 1 && args[0] == "--help" {
        println!("Usage: terracry [output.bmp]\n       terracry --render scene.json output.bmp");
        return Ok(());
    }

    let (scene, output) = match args.as_slice() {
        [output] => (Scene::default(), PathBuf::from(output)),
        [flag, input, output] if flag == "--render" => {
            (Scene::open(&PathBuf::from(input))?, PathBuf::from(output))
        }
        _ => {
            return Err("Usage: terracry [output.bmp] or --render scene.json output.bmp".into());
        }
    };
    let (width, height) = (scene.width, scene.height);
    bitmap::render(&scene, &output)?;
    println!("Rendered {} × {} to {}", width, height, output.display());
    Ok(())
}
