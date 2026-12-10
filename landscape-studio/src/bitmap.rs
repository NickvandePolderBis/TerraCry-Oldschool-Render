//! BMP rendering and atomic output, with per-job application render distance.
//! Editor jobs pass their active preference; command-line exports load defaults.
use crate::{landscape::Renderer, scene::Scene};
use std::{io, path::Path};

pub fn render(scene: &Scene, path: &Path) -> io::Result<()> {
    let settings = crate::app_settings::AppSettings::load().map_err(io::Error::other)?;
    render_with_distance(scene, path, settings.render_distance)
}

pub fn render_with_distance(scene: &Scene, path: &Path, distance: f32) -> io::Result<()> {
    let (width, height) = (scene.width, scene.height);
    let rgb = Renderer::new(scene, false)
        .with_distance(distance)
        .rgb(width, height);
    write(path, width, height, |x, y| {
        let start = ((y * width + x) * 3) as usize;
        [rgb[start], rgb[start + 1], rgb[start + 2]]
    })
}

fn write(
    path: &Path,
    width: u32,
    height: u32,
    pixel: impl Fn(u32, u32) -> [u8; 3],
) -> io::Result<()> {
    let row_size = (width * 3).next_multiple_of(4);
    let image_size = row_size * height;
    crate::file_output::write(path, |file| {
        // A 14-byte BMP file header followed by the 40-byte BITMAPINFOHEADER.
        file.write_all(b"BM")?;
        file.write_all(&(54 + image_size).to_le_bytes())?;
        file.write_all(&[0; 4])?;
        file.write_all(&54u32.to_le_bytes())?;
        file.write_all(&40u32.to_le_bytes())?;
        file.write_all(&width.to_le_bytes())?;
        file.write_all(&height.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&24u16.to_le_bytes())?;
        file.write_all(&0u32.to_le_bytes())?;
        file.write_all(&image_size.to_le_bytes())?;
        file.write_all(&[0; 16])?;

        let padding = [0; 3];
        let padding = &padding[..(row_size - width * 3) as usize];
        for y in (0..height).rev() {
            for x in 0..width {
                let [red, green, blue] = pixel(x, y);
                file.write_all(&[blue, green, red])?;
            }
            file.write_all(padding)?;
        }
        Ok(())
    })
}
