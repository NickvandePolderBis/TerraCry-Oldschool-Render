//! Lossless, deduplicated texture assets for version 2 scene documents.
//!
//! The file keeps ordinary scene settings plus a table of base64 RGB8 PNGs.
//! Bindings attach each asset to an object, terrain or water material channel.
//! Packing removes maps only from a cloned scene; unpacking restores independent
//! editable RGB buffers before validation/rendering. No resampling, color-space
//! conversion or JPEG recompression occurs. Legacy material files remain intact.
use super::{MAX_ITEMS, ObjectMaterial, Scene};
use crate::image_material::ImageMaterial;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageDecoder, ImageEncoder, codecs::png};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{self, Cursor},
};

const MAX_TEXTURES: usize = (MAX_ITEMS + 2) * 4;
// An uncompressed 512 × 512 RGB PNG comfortably fits under this limit.
const MAX_PNG_BYTES: usize = 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TextureAsset {
    png_base64: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum MaterialTarget {
    Object { index: usize },
    Terrain,
    Water,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Channel {
    Image,
    NormalMap,
    RoughnessMap,
    HeightMap,
}

impl Channel {
    const ALL: [Self; 4] = [
        Self::Image,
        Self::NormalMap,
        Self::RoughnessMap,
        Self::HeightMap,
    ];

    fn slot(self, material: &mut ObjectMaterial) -> &mut Option<ImageMaterial> {
        match self {
            Self::Image => &mut material.image,
            Self::NormalMap => &mut material.normal_map,
            Self::RoughnessMap => &mut material.roughness_map,
            Self::HeightMap => &mut material.height_map,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TextureBinding {
    target: MaterialTarget,
    channel: Channel,
    texture: usize,
}

/// Extract maps from the document copy, comparing dimensions and every RGB byte.
pub(super) fn pack(scene: &mut Scene) -> io::Result<(Vec<TextureAsset>, Vec<TextureBinding>)> {
    let mut assets = Vec::new();
    let mut bindings = Vec::new();
    let mut known = HashMap::<ImageMaterial, usize>::new();
    let objects = scene
        .objects
        .iter_mut()
        .enumerate()
        .map(|(index, object)| (MaterialTarget::Object { index }, &mut object.material));
    let surfaces = scene
        .terrain_surface
        .iter_mut()
        .map(|s| (MaterialTarget::Terrain, &mut s.material))
        .chain(
            scene
                .water_surface
                .iter_mut()
                .map(|s| (MaterialTarget::Water, &mut s.material)),
        );
    for (target, material) in objects.chain(surfaces) {
        for channel in Channel::ALL {
            if let Some(image) = channel.slot(material).take() {
                let texture = if let Some(&index) = known.get(&image) {
                    index
                } else {
                    let mut bytes = Vec::new();
                    png::PngEncoder::new_with_quality(
                        &mut bytes,
                        png::CompressionType::Best,
                        png::FilterType::Adaptive,
                    )
                    .write_image(
                        &image.pixels,
                        image.width,
                        image.height,
                        image::ExtendedColorType::Rgb8,
                    )
                    .map_err(io::Error::other)?;
                    let index = assets.len();
                    assets.push(TextureAsset {
                        png_base64: STANDARD.encode(bytes),
                    });
                    known.insert(image, index);
                    index
                };
                bindings.push(TextureBinding {
                    target,
                    channel,
                    texture,
                });
            }
        }
    }
    Ok((assets, bindings))
}

/// Decode bounded RGB8 assets and reject broken, duplicate or conflicting links.
pub(super) fn unpack(
    scene: &mut Scene,
    assets: Vec<TextureAsset>,
    bindings: Vec<TextureBinding>,
) -> io::Result<()> {
    if assets.len() > MAX_TEXTURES || bindings.len() > MAX_TEXTURES {
        return Err(io::Error::other("Too many scene textures or bindings"));
    }
    let mut images = Vec::with_capacity(assets.len());
    for asset in assets {
        if asset.png_base64.len() > MAX_PNG_BYTES.div_ceil(3) * 4 {
            return Err(io::Error::other("Scene texture exceeds PNG size limit"));
        }
        let bytes = STANDARD
            .decode(asset.png_base64)
            .map_err(io::Error::other)?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(512);
        limits.max_image_height = Some(512);
        limits.max_alloc = Some(8 * 1024 * 1024);
        let decoder =
            png::PngDecoder::with_limits(Cursor::new(bytes), limits).map_err(io::Error::other)?;
        let (width, height) = decoder.dimensions();
        if !(1..=512).contains(&width)
            || !(1..=512).contains(&height)
            || decoder.color_type() != image::ColorType::Rgb8
        {
            return Err(io::Error::other(
                "Scene texture must be a 1–512 pixel RGB8 PNG",
            ));
        }
        let mut pixels = vec![0; width as usize * height as usize * 3];
        decoder.read_image(&mut pixels).map_err(io::Error::other)?;
        images.push(ImageMaterial {
            width,
            height,
            pixels,
        });
    }
    let mut used = vec![false; images.len()];
    for binding in bindings {
        let image = images
            .get(binding.texture)
            .ok_or_else(|| io::Error::other("Scene texture reference is missing"))?;
        let material = match binding.target {
            MaterialTarget::Object { index } => {
                scene.objects.get_mut(index).map(|o| &mut o.material)
            }
            MaterialTarget::Terrain => scene.terrain_surface.as_mut().map(|s| &mut s.material),
            MaterialTarget::Water => scene.water_surface.as_mut().map(|s| &mut s.material),
        }
        .ok_or_else(|| io::Error::other("Scene texture target is missing"))?;
        let slot = binding.channel.slot(material);
        if slot.is_some() {
            return Err(io::Error::other(
                "Duplicate or conflicting scene texture binding",
            ));
        }
        *slot = Some(image.clone());
        used[binding.texture] = true;
    }
    if used.contains(&false) {
        return Err(io::Error::other(
            "Scene contains unreferenced texture assets",
        ));
    }
    Ok(())
}
