# Source map

TerraCry starts in `main.rs`, which embeds `../assets/terracry-icon.png` as the window icon. The main areas to edit are:

- `scene_templates.rs`: starter scene catalog and file loading; edit template scene files in `../landscape/`.
- `scene.rs`: scene, object, material and environment settings and defaults.
- `scene/terrain_detail.rs`: classic waves, rocky terrain and dune relief; add terrain profiles here.
- `scene/document.rs`: scene file reading, writing and validation.
- `landscape/cylinder.rs`: exact capped-cylinder and disc intersections.
- `landscape/terrain_cache.rs`: sampled preview heights and fallback to procedural terrain.
- `landscape.rs`: ray tracing, procedural textures and lighting.
- `../Testing/unit/landscape.rs`: renderer regression tests.
- `editor.rs`: editor state, scene navigation and document actions.
- `editor/home.rs`: startup screen, settings and template selection.
- `editor/palette.rs`: controls for terrain, objects, materials and output.
- `editor/viewport.rs`: scene viewport, selection and camera controls.
- `editor/theme.rs`: editor colors, panel styling and tool icons.
- `../Testing/unit/editor.rs`: editor and document regression tests.
- `material_presets.rs`: built-in object material settings.
- `material_file.rs`: `.mat` file reading and writing.
- `render_style.rs`: selectable image finishes.
- `bitmap.rs` and `file_output.rs`: bitmap output and safe file writing.

Material templates are in `../materials/`. Editing a template changes that file;
the built-in preset menu currently uses `material_presets.rs` independently.

All Rust unit tests are collected in `../Testing/unit/`; each remains attached to its original module so it can test private implementation details.

To investigate rendering performance, run from `landscape-studio`:

```sh
cargo test benchmark_template_previews -- --ignored --nocapture
```

This measures three complete 520×390 preview renders per template, including cache
construction. For a manual visual check, set `LANDSCAPE_RENDER_CHECK_DIR` to an output
folder and run `cargo test export_template_render_checks -- --ignored --nocapture`.
It writes BMP exports and PPM previews without changing any saved scenes.

Release build instructions and platform requirements: `../../BUILDING.md`; scripts live in `../scripts/`.

Image materials: `image_material.rs` imports PNG/JPEG color maps, embeds a maximum
512-pixel RGB copy in scene/material JSON, and samples repeating X/Z coordinates.
Load one from Objects → Image Texture; Texture scale and Scale material with object
control placement. An example from the supplied pack is in
`../assets/textures/concrete-tiles-albedo.jpg`. Normal and roughness maps plus displacement images used as bump relief can be
loaded from the Materials tab for the selected object. All maps share planar
coordinates and are embedded in saved files. Roughness changes specular highlight
width; reflections remain sharp. Height relief changes shading only, not geometry
or silhouettes. PNG/JPEG maps are supported; EXR is not. Regression checks live in `../Testing/unit/image_material.rs`.
The image decoder dependency and its enabled formats are declared in Cargo.toml.

The object inspector keeps basic object controls visible and switches between
Transform (default), Procedural Texture, Image Texture, and Object Material.
Image Texture → Load texture folder imports one complete PNG/JPEG map set by
filename (albedo/basecolor/diffuse/color, normal, roughness, displacement/height).
Missing or duplicate map types are reported without changing the material;
unsupported files are ignored. DirectX-tagged normal maps enable green inversion.
Folder import regression tests are in `Testing/unit/image_material.rs`.

Texture scale displays ten units per stored frequency (10 equals the old 1).
Its logarithmic slider supports 0.1–200, allowing gentler low-frequency tiling
without changing the appearance of existing saved materials.

Image Texture now provides Planar, Box and Triplanar mapping. Planar retains
legacy X/Z projection; Box chooses the dominant object-aligned face; Triplanar
blends three projections using geometric-normal weights. Color, roughness,
normal and height maps share these projections in `landscape.rs`. The mapping
choice is serialized with the material; older documents default to Planar.
