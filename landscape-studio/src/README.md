# Source map

TerraCry starts in `main.rs`, which embeds `../assets/terracry-icon.png` as the window icon. The main areas to edit are:

- `scene_templates.rs`: starter scene catalog and file loading; edit template scene files in `../landscape/`.
- `scene.rs`: scene, object, material and environment settings and defaults.
- `scene/terrain_detail.rs`: classic waves, rocky terrain and dune relief; add terrain profiles here.
- `scene/generated_terrain.rs`: seeded diamond-square landform recipes and height generation.
- `terrain_geometry_cache.rs`: bounded immutable terrain reuse keyed only by geometry inputs. Heightfields and ray meshes each retain up to 32 entries across camera/material edits; geometry edits select new entries. Wireframes use the shared heightfields, and hidden rendered previews are deferred until Rendered mode is active.
- `landscape/generated_terrain.rs`: quadtree ray intersections and altitude/slope colors for landform objects.
- `editor/generated_terrain.rs`: Terrain Lab creation and selected-landform controls.
- `scene/document.rs`: scene file reading, writing and validation.
- `scene/texture_storage.rs`: lossless PNG texture assets and per-scene deduplication.
- `landscape/cylinder.rs`: exact capped-cylinder and disc intersections.
- `landscape/terrain_cache.rs`: lazy world-anchored preview height tiles and consistent interpolation outside the cache.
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
It writes full-size PNG exports, 640×480 gallery previews and PPM viewport
previews without changing any saved scenes. After reviewing them, copy the
`*.template.png` thumbnails beside the matching templates in `../landscape/`.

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

Viewport geometry and object picking share a configurable ray distance (400 units by default) in
`landscape.rs` (including secondary rays and object shadows). Camera rays sample
only the viewport; conservative object bounds reject missed rays before detailed
intersection work. Off-screen objects remain available for reflections and shadows.
Water still extends to the horizon. Terrain shadows retain their shorter sampling range.

Preview terrain tiles initialize only where rays need them and use a fixed world
lattice, so moving the camera does not shift hill geometry. Preview normals sample
the same cached surface, with distance-dependent slope filtering to reduce shimmer.
Exports keep procedural geometry. Preview remains single-sample, so some edge
aliasing is still possible. Renderer regression tests cover distant primitive
visibility/picking and terrain stability across camera and cache boundaries.

Object Position uses numeric drag fields at 0.02 units per pointer pixel; click a
value to type an exact coordinate. Existing position limits remain -100 to 100.
Scale and rotation retain their sliders.

Application settings: `app_settings.rs` loads and validates
`../settings.defaults.json`. This file defines every setting exposed in the
Settings menu: `render_distance` (50–2000 scene units, initially 400) and `theme`
(`Green`, `Blue`, or `Amber`). Edit the JSON by hand, then restart or click
Restore defaults to reload it. UI edits apply for the session and do not rewrite
the defaults or scene documents. Invalid files display an error; startup uses the
bundled defaults if loading fails. No new dependencies are required.

`editor/settings.rs` draws the modal sidebar, search, Performance and Appearance
pages using the existing editor colors. Both Home and the editor Settings buttons
open it. Close with ×, Escape, or a backdrop click. Active distance is captured
per preview/export job and also used for picking; an export already running keeps
its original distance. Camera movement and sculpting are blocked while settings
are open. The terrain cache keeps its bounded memory window and interpolates
samples outside it, so very large distances cost more CPU work.

For packaged apps, place `settings.defaults.json` beside the executable to
override the project copy; embedded defaults are used if neither file exists.
Command-line BMP exports also load these defaults. Validation and renderer tests
live in `Testing/unit/app_settings.rs`, `Testing/unit/landscape.rs` and
`Testing/unit/editor.rs`.

Grazing-angle viewport performance: `../../research/rendering/viewport-performance.md` records
canyon benchmark results and the fixed-step terrain / distant-reflection costs.
Run `cargo test benchmark_canyon_view_costs -- --ignored --nocapture` to compare
camera angles, distance limits, warm caches and individual rendering features.

Application admin mode: `launch.rs` parses startup commands and defines the shared
`AppMode` type. Launch with `cargo run -- --admin` from `landscape-studio`, run a
built executable with `terracry --admin`, or double-click
`../../Launch TerraCry Admin.command`. Ordinary launches use `AppMode::Standard`.
The window title, Home screen and editor header identify admin sessions.
Settings → Admin provides session diagnostics as the first gated feature.

To attach functionality, check `self.app_mode.is_admin()` in editor modules before
showing admin controls and at the start of any admin operation. For functionality
outside the editor, pass `AppMode` explicitly and use the same check. Keep these
checks in the action handler as well as the UI if an operation can also be called
through shortcuts or other routes. The mode is fixed at startup and is never
saved in settings or scene files; restart normally to leave admin mode. This is
an application feature gate, not authentication or OS administrator privileges.
`--admin` is an editor-only option; mixing it with render arguments is rejected.
Launch parsing and feature-gate tests live in `Testing/unit/launch.rs`.
No dependencies were added; Cargo.toml remains the dependency manifest.

Artificial lighting: `scene/lighting.rs` defines up to eight serializable radial
(point) lights; `scene/document.rs` validates their bounds. Old scenes default to
no lamps. `editor/lighting.rs` adds **Sky & Fog → Radial Lights** controls for
position, color, relative intensity, attenuation floor, enable and shadow flags.
Normal scene undo/redo, save/open, preview and export include these lights.

`landscape/lighting.rs` sums colored Lambert/Phong contributions from the sun and
local lights. Lamps have bounded inverse-square attenuation and finite shadow
segments; transparent blockers filter both diffuse and specular illumination.
Terrain receives diffuse lighting and water receives shadowed highlights.
Ambient fill and classic reflection/material controls stay independent. The
attenuation floor is not a soft-shadow control. Correcting sunlight color and
shadowed highlights can change existing scene renders even without lamps.
See `../../research/lighting/artificial-lighting.md` for source/access notes, equations,
Bryce manual references, limitations and the visual-example command.
Regression tests and the optional comparison exporter are in
`../Testing/unit/lighting.rs`. Dependencies remain declared in Cargo.toml;
this feature adds none.

The Home template gallery discovers `*.template.terra` files in the landscape
folder beside the executable (or in the project folder for debug builds).
`scene_templates.rs` supplies curated descriptions where available and derives
other names from filenames. `editor/home.rs` loads sibling `.template.png`
images on opening; missing previews are rendered in a background thread when
selected and saved beside the scene when the folder is writable. Scene loading
remains available if rendering or saving a preview fails. Reopen the gallery to
pick up added files. Selecting Load scene opens an unsaved copy. Release scripts
copy scene templates and any existing previews into the distribution folder.

These compositions use seeded terrain objects, deliberate camera placement,
layer colors, classic reflective materials and separate atmosphere palettes.
The saved output is 960×720 with Fine antialiasing and four ray levels. Gallery
images are downsampled actual engine renders, with no external reference art
used as a scene background. References, composition notes and a contact sheet
are in `../../research/scenes/template-rework.md`. No dependencies were added;
Cargo.toml remains the dependency manifest. Template validation, thumbnail asset
checks, save/open round trips and the optional exporter live in
`../Testing/unit/editor.rs`.

Torus appears before Cusgon in `Shape::ALL`. Its object-space major radius is
0.7 and tube radius is 0.3, around the Y axis. `landscape.rs` uses a signed
 distance field and the existing sphere marcher; `editor/viewport.rs` draws its
matching wireframe. Scaling, rotation, materials, picking and saving use the
existing object pipeline. No dependencies added.

Image-textured objects use the Object Material diffuse color control as a
texture tint. White preserves the original image, while other colors multiply
its pixels before lighting; removing the image restores the solid diffuse color.
Terrain and water image materials use the same tint. Existing scenes and
materials default to white, and roughness maps continue to control shininess.

The selected torus also offers **Square profile** in its object controls. This
replaces the round tube with a flat-topped annular wall (inner radius 0.4,
outer radius 1.0, half-height 0.3); vertical scaling makes wells or towers.
The renderer and viewport share these dimensions, and older scenes default to
the original round profile. Cusgon remains a solid adjustable-sided platform.

Terrain optimizations retained from earlier template work: flat unsculpted terrain uses
an analytic plane intersection and bypasses height tiles. Signed-distance
primitives march only within their conservative local bounding sphere. These
optimizations apply to preview and export without reducing image resolution.
Smooth hills without procedural roughness or sculpt edits additionally use a
conservative Gaussian slope bound to skip empty ray segments. Sculpting or
adding roughness automatically selects the existing general terrain marcher.

Terrain acceleration: `landscape/terrain_bounds.rs` computes conservative height
intervals over ray-segment rectangles. Each Gaussian hill contributes analytic
minimum/maximum heights; procedural and sculpted relief contribute conservative
bounds. Preview bounds include neighboring interpolation vertices. Empty segments
are skipped before the existing fine intersection marcher, for camera rays,
reflections/refractions and local-light shadows. Resolution, ray depth, scene
geometry and material settings do not change. This also accelerates detailed
terrain; it does not require the simplified starter scenes.
`Testing/unit/terrain_bounds.rs` checks bounds against sampled heights and provides
`cargo test compare_terrain_acceleration -- --ignored --nocapture` to compare
unchanged scenes at 520×390 preview and 1040×780 antialiased export resolutions.

Terrain and water can use reusable object-style materials. In Materials Lab →
Terrain Texture or Water → Water Texture, enable a surface material, choose
procedural patterns or load PNG/JPEG maps (individually or as a named texture
folder), and adjust mapping and scale. Load/Save .mat uses the same version 1
material files as objects, so the color and material settings can move between
all three. Scene files embed the assigned maps; older scenes retain their
original appearance. Disabling a surface material removes its assignment, so
save it first if you want to reuse it. Scene input is limited to 512 MiB so older
files with verbose embedded pixel arrays can be migrated. Surface maps use world-space coordinates; height maps
change shading, not geometry. Terrain uses material ambient, diffuse and
specular response; water uses its existing ripple and reflection model with the
material color, normal, roughness and reflection controls. Other object-specific
properties such as refraction and transparency are stored in the MAT file but
are not applied to terrain or water.

Scene storage: `Scene::save` now writes version 2 JSON for both `.terra` and
`.json` destinations. Each distinct image (dimensions plus exact RGB bytes) is
encoded once as a lossless RGB8 PNG in `textures[].png_base64`. The
`texture_bindings` list maps asset indices to an object index, terrain or water,
and the `image`, `normal_map`, `roughness_map` or `height_map` channel. The matching
inline image fields in `scene` are null until the loader restores the bindings.
All assets travel with the file; no external texture paths are required. PNG
does not resize, quantize or apply gamma/color-space conversions to stored maps.
Each material receives an independent editable pixel buffer when loaded.

`terrain.sculpt` is a row-major 65 × 65 grid of additive brush height offsets,
bilinearly sampled over the terrain. A missing key reconstructs 4,225 zeroes;
an untouched grid is omitted on save. Edited grids retain all `f32` samples,
including negative values and signed zero. Terrain visibility does not discard
edits. Procedural hills/detail, lighting, cameras and other settings are stored
normally, preserving the existing Bryce-style renderer.

The loader supports legacy version 1 inline arrays as well as version 2 assets.
Older application builds cannot open version 2 documents. Material `.mat` files
retain their existing version 1 encoding. PNG size/dimensions, binding targets,
duplicate references to a channel and scene value ranges are checked before use.
Saving streams JSON through the existing atomic file writer. Dependencies are
listed in `../Cargo.toml`: `image` supplies PNG and `base64` transports PNG bytes
inside JSON. Base64 adds roughly one third to PNG size in exchange for keeping
the document readable with standard JSON tools.

Storage regression tests are in `../Testing/unit/scene_storage.rs`. To compact
an existing file with scene equality and preview/export pixel checks, run from
`landscape-studio` (set the two paths deliberately; output is overwritten):

```sh
TERRACRY_SCENE_INPUT=/path/to/old.terra \
TERRACRY_SCENE_OUTPUT=/path/to/compact.terra \
cargo test compact_scene_file -- --ignored --nocapture
```

The migrated Orbs template shrank from 89,718,726 to 865,013 bytes and from
4,723,324 to 533 lines, retaining its two unique textures across six bindings.
Measurements and storage tradeoffs are recorded in `../../research/storage/scene-storage.md`.

Generated terrain objects: **Terrain → Generate Landform** adds a Mountain,
Rolling hills or Island group in Small (8 units), Medium (16) or Large (32) sizes.
The separate object appears in the scene list and supports transforms, duplicate,
delete, visibility and undo/redo. Ruggedness, seed and thermal erosion can be edited
in its inspector without removing materials. Island creation enables water if
hidden; undo restores both the object and water settings. Existing ground geometry
is retained. Island groups are one object, rather than individually movable islands.

The generator uses a 129 × 129 diamond-square field, domain warping, shaped
boundaries and optional thermal relaxation. Versioned recipes are saved instead
of height arrays; unknown recipe versions and invalid parameters are rejected.
`Shape::ALL` remains the stock primitive catalog; generated Terrain objects use
the Terrain Lab. The renderer lazily builds each object's min/max quadtree and
uses the same triangular surface for preview/export, picking and shadow/reflection
rays. Legacy terrain rendering is unchanged. Generated meshes are not scene data
and do not affect undo equality or file size.

Landforms use the existing **Load .mat**, material presets, procedural patterns,
and **Image Texture** controls. Color, normal, roughness and bump-height maps remain
embedded using the version 2 scene asset table. Triplanar projection is the default.
Optional altitude/slope colors provide rock, sand and mountain snow; image color
maps override them. Generator color bands are saved in the scene, not `.mat` files.
The global Heightmap brush still edits the original ground; imported material
height maps change shading, not generated geometry. No new Rust dependencies.

Regression tests are `../Testing/unit/generated_terrain*.rs`. Research is now
indexed at `../../research/README.md`, with PDFs under `sources/<topic>/`, notes
under topic folders and render fixtures under `examples/<topic>/`. See
`../../research/terrain/terrain-generation.md` for source/page references,
implementation tradeoffs and the command for exporting example scenes and PNGs.
