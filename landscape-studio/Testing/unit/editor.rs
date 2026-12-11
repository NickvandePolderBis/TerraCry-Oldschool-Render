//! Regression tests for editor actions and scene persistence.

use super::*;
use crate::scene::{Object, Shape};

#[test]
fn hidden_rendered_preview_stays_dirty_without_starting_workers() {
    let ctx = Context::default();
    let mut editor = Editor::new(&ctx);
    for mode in [ViewMode::Wireframe, ViewMode::Heightmap] {
        editor.mode = mode;
        editor.preview_dirty = true;
        editor.update_jobs(&ctx);
        assert!(editor.preview_dirty);
        assert!(editor.preview_job.is_none());
    }
    editor.mode = ViewMode::Rendered;
    editor.update_jobs(&ctx);
    assert!(!editor.preview_dirty);
    assert!(editor.preview_job.is_some());
}

#[test]
fn new_documents_start_on_a_flat_white_plane_with_an_editor_grid() {
    let ctx = Context::default();
    let mut editor = Editor::new(&ctx);
    let scene = editor.scene.clone();
    assert!(scene.terrain.visible && scene.terrain.hills.is_empty());
    assert!(!scene.water.visible && scene.objects.is_empty());
    assert_eq!(scene.terrain.height_at(3.0, 7.0), 0.0);
    assert_eq!(scene.materials.grass, [1.0; 3]);
    assert!(scene.terrain.preview_grid);

    editor.replace_document(Scene::default(), None);
    editor.handle_action(&ctx, Action::New);
    assert_eq!(editor.scene, scene);

    let mut without_grid = scene.clone();
    without_grid.terrain.preview_grid = false;
    let render = |scene, preview| Renderer::new(scene, preview).rgb(96, 72);
    assert_ne!(render(&scene, true), render(&without_grid, true));
    assert_eq!(render(&scene, false), render(&without_grid, false));
}

#[test]
fn undo_groups_a_continuous_brush_stroke() {
    let ctx = Context::default();
    let mut editor = Editor::new(&ctx);
    let baseline = editor.scene.clone();
    editor.scene.terrain.brush(0.0, 7.0, 5.0, 2.0);
    editor.capture_edits(true);
    editor.scene.terrain.brush(1.0, 7.0, 5.0, 2.0);
    editor.capture_edits(false);
    let sculpted = editor.scene.clone();
    assert_ne!(baseline, sculpted);
    assert_eq!(editor.undo.len(), 1);
    editor.handle_action(&ctx, Action::Undo);
    assert_eq!(editor.scene, baseline);
    editor.handle_action(&ctx, Action::Redo);
    assert_eq!(editor.scene, sculpted);
}

#[test]
fn older_skies_receive_the_original_cloud_seed() {
    let sky = crate::scene::Sky::default();
    let mut value = serde_json::to_value(&sky).unwrap();
    value.as_object_mut().unwrap().remove("cloud_seed");
    let restored: crate::scene::Sky = serde_json::from_value(value).unwrap();
    assert_eq!(restored, sky);
}

#[test]
fn older_objects_receive_default_materials() {
    let object = Object::new(Shape::Sphere, [0.0, 1.0, 2.0]);
    let mut value = serde_json::to_value(&object).unwrap();
    value.as_object_mut().unwrap().remove("material");
    let restored: Object = serde_json::from_value(value).unwrap();
    assert_eq!(restored, object);
}

#[test]
fn saved_edits_round_trip_to_bitmap() -> io::Result<()> {
    let folder = tempfile::tempdir()?;
    let document = folder.path().join("edited.landscape.json");
    let preview = folder.path().join("edited.bmp");
    let baseline = folder.path().join("baseline.bmp");
    let mut scene = Scene {
        width: 113,
        height: 64,
        ..Scene::default()
    };
    bitmap::render(&scene, &baseline)?;
    scene.terrain.brush(0.0, 4.0, 7.0, 5.0);
    scene.sky.haze = 0.045;
    scene.sky.cloud_seed = 42;
    scene.water.level = 0.4;
    scene.water.ripple_scale = 1.5;
    scene.water.ripple_seed = 17;
    let mut object = Object::new(Shape::Box, [0.0, 1.8, 3.0]);
    object.scale = [0.8, 1.2, 0.6];
    object.rotation[1] = 40.0;
    object.material.reflection = 0.3;
    object.material.transparency = 0.5;
    object.material.transparent_color = [0.8, 0.9, 1.0];
    object.material.pattern = crate::scene::TexturePattern::Marble;
    object.material.bump = 0.2;
    scene.antialiasing = crate::scene::Antialiasing::Fine;
    scene.ray_depth = 6;
    scene.objects.push(object);
    scene.save(&document)?;
    let loaded = Scene::open(&document)?;
    assert_eq!(scene, loaded);
    bitmap::render(&loaded, &preview)?;
    let rendered = std::fs::read(preview)?;
    assert_eq!(&rendered[..2], b"BM");
    assert_eq!(&rendered[18..22], &113u32.to_le_bytes());
    assert_eq!(&rendered[22..26], &64u32.to_le_bytes());
    assert_eq!(rendered.len(), 54 + 340 * 64);
    assert_ne!(rendered, std::fs::read(baseline)?);
    Ok(())
}

#[test]
fn gallery_discovers_scene_templates_in_stable_order() {
    let folder = tempfile::tempdir().unwrap();
    for name in [
        "zebra-ridge.template.terra",
        "alpine-mirror.template.terra",
        "ignore.terra",
        "ignore.template.png",
    ] {
        std::fs::write(folder.path().join(name), "").unwrap();
    }
    let templates = crate::scene_templates::discover_in(folder.path()).unwrap();
    assert_eq!(
        templates
            .iter()
            .map(|template| template.name.as_str())
            .collect::<Vec<_>>(),
        ["Alpine Mirror", "Zebra Ridge"]
    );
    assert_eq!(
        templates[1].path,
        folder.path().join("zebra-ridge.template.terra")
    );
}

#[test]
fn discovered_project_templates_open() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("landscape");
    for template in crate::scene_templates::discover_in(&folder).unwrap() {
        Scene::open(&template.path)
            .unwrap_or_else(|error| panic!("{}: {error}", template.path.display()));
    }
}

#[test]
fn startup_templates_are_valid_and_renderable() {
    for id in 0..crate::scene_templates::TEMPLATES.len() {
        let scene = crate::scene_templates::build(id).unwrap();
        scene.validate().unwrap();
        let pixels = Renderer::new(&scene, true).rgb(32, 24);
        assert_eq!(pixels.len(), 32 * 24 * 3);
        let restored: Scene =
            serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();
        assert_eq!(restored, scene);
        // Every selectable scene ships with a real, correctly proportioned render.
        let thumbnail = image::open(
            crate::scene_templates::path(id)
                .unwrap()
                .with_extension("png"),
        )
        .unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (640, 480));
    }
}

/// Manual, repeatable measurement at the editor's settled preview resolution.
#[test]
#[ignore = "manual template render timing; run with --ignored --nocapture"]
fn benchmark_template_previews() {
    for id in 0..crate::scene_templates::TEMPLATES.len() {
        let scene = crate::scene_templates::build(id).unwrap();
        let mut times = Vec::new();
        for _ in 0..3 {
            let start = std::time::Instant::now();
            std::hint::black_box(Renderer::new(&scene, true).rgb(520, 390));
            times.push(start.elapsed().as_millis());
        }
        times.sort();
        eprintln!(
            "Template {id}: median {} ms at 520x390 ({times:?})",
            times[1]
        );
    }
}

/// Export the actual scene dimensions plus gallery thumbnails and editor previews.
/// Copy the generated *.template.png files beside their scenes after visual review.
#[test]
#[ignore = "manual visual check; set LANDSCAPE_RENDER_CHECK_DIR to an output folder"]
fn export_template_render_checks() {
    let folder = std::path::PathBuf::from(
        std::env::var_os("LANDSCAPE_RENDER_CHECK_DIR").expect("Set an output folder"),
    );
    std::fs::create_dir_all(&folder).unwrap();
    for id in 0..crate::scene_templates::TEMPLATES.len() {
        let scene = crate::scene_templates::build(id).unwrap();
        let filename = std::path::Path::new(crate::scene_templates::TEMPLATES[id].2);
        let rgb = Renderer::new(&scene, false).rgb(scene.width, scene.height);
        let rendered = image::RgbImage::from_raw(scene.width, scene.height, rgb).unwrap();
        rendered
            .save(folder.join(filename.with_extension("render.png")))
            .unwrap();
        image::imageops::resize(&rendered, 640, 480, image::imageops::FilterType::Lanczos3)
            .save(folder.join(filename.with_extension("png")))
            .unwrap();
        let rgb = Renderer::new(&scene, true).rgb(520, 390);
        let mut ppm = b"P6\n520 390\n255\n".to_vec();
        ppm.extend(rgb);
        std::fs::write(folder.join(format!("preview-{id}.ppm")), ppm).unwrap();
    }
}

#[test]
fn starter_templates_round_trip_as_terra() {
    let folder = tempfile::tempdir().unwrap();
    for (id, &(_, _, filename)) in crate::scene_templates::TEMPLATES.iter().enumerate() {
        let template = crate::scene_templates::build(id).unwrap();
        let path = folder.path().join(filename);
        template.save(&path).unwrap();
        assert_eq!(Scene::open(&path).unwrap(), template);
    }
}

#[test]
fn home_action_returns_to_start_and_clears_document_state() {
    let ctx = Context::default();
    let mut editor = Editor::new(&ctx);
    editor.show_home = false;
    editor.replace_document(Scene::default(), Some(PathBuf::from("example.terra")));
    editor.handle_action(&ctx, Action::Home);
    assert!(editor.show_home);
    assert_eq!(editor.scene, Scene::blank());
    assert!(editor.file.is_none());
    assert_eq!(editor.scene, editor.saved);
}

#[test]
fn settings_modal_opens_and_escape_closes_it() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new(&ctx);
    editor.show_settings = true;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024.0, 768.0),
        )),
        ..Default::default()
    };
    let output = ctx.run(input.clone(), |ctx| editor.settings_window(ctx));
    assert!(editor.show_settings);
    assert!(!output.shapes.is_empty());
    let mut input = input;
    input.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input, |ctx| editor.settings_window(ctx));
    assert!(!editor.show_settings);
}
