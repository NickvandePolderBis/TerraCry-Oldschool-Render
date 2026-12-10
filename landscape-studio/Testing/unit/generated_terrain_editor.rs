//! Editor checks for creation, sizes, material retention and undo of water edits.
use super::*;

#[test]
fn landform_creation_is_undoable_and_preserves_existing_ground() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new(&ctx);
    let original = editor.scene.clone();
    editor.terrain_generator.recipe.kind = Landform::Islands;
    editor.terrain_generator.size = TerrainSize::Large;
    editor.create_landform();
    editor.capture_edits(false);
    assert_eq!(editor.scene.objects.len(), 1);
    assert_eq!(editor.object, Some(0));
    assert_eq!(editor.scene.terrain, original.terrain);
    assert!(editor.scene.water.visible);
    assert_eq!(
        editor.scene.objects[0].scale,
        TerrainSize::Large.scale(Landform::Islands)
    );
    editor.scene.validate().unwrap();
    let generated = editor.scene.clone();
    editor.handle_action(&ctx, super::super::Action::Undo);
    assert_eq!(editor.scene, original);
    editor.handle_action(&ctx, super::super::Action::Redo);
    assert_eq!(editor.scene, generated);
}

#[test]
fn generator_and_object_controls_draw_and_creation_obeys_object_limit() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| editor.terrain_generator_ui(ui));
    });
    editor.create_landform();
    let before = editor.scene.objects[0].clone();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default()
            .show(ctx, |ui| object_controls(ui, &mut editor.scene.objects[0]));
    });
    assert_eq!(editor.scene.objects[0], before);
    editor.scene.objects.resize(MAX_ITEMS, before);
    editor.create_landform();
    assert_eq!(editor.scene.objects.len(), MAX_ITEMS);
}
