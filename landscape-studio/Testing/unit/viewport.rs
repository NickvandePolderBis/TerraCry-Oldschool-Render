//! Tests for viewport behavior.

use super::*;

#[test]
fn heightmap_pointer_raises_and_lowers_terrain() {
    let ctx = Context::default();
    let mut editor = Editor::new(&ctx);
    let rect = Rect::from_min_size(pos2(40.0, 40.0), vec2(256.0, 256.0));
    let cursor = rect.center();
    let mut frame = |events, modifiers| {
        let input = egui::RawInput {
            events,
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| editor.sculpt_view(ui, rect));
        });
        editor.scene.terrain.height_at(0.0, 20.0)
    };
    let click = |pressed, modifiers| egui::Event::PointerButton {
        pos: cursor,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    let none = egui::Modifiers::NONE;
    let shift = egui::Modifiers::SHIFT;
    let initial = frame(vec![egui::Event::PointerMoved(cursor)], none);
    frame(vec![click(true, none)], none);
    let raised = frame(vec![click(false, none)], none);
    assert!(raised > initial);
    frame(vec![click(true, shift)], shift);
    let lowered = frame(vec![click(false, shift)], shift);
    assert!((lowered - initial).abs() < 0.0001);
}
