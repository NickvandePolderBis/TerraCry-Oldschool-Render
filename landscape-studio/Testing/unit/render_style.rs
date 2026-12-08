//! Tests for render style behavior.

use super::*;

#[test]
fn original_preserves_bytes_and_every_look_differs() {
    let source = vec![40, 100, 160, 200, 220, 180];
    let mut original = source.clone();
    RenderStyle::Original.apply(&mut original, 2);
    assert_eq!(original, source);
    let outputs: Vec<_> = RenderStyle::ALL
        .into_iter()
        .map(|style| {
            let mut pixels = source.clone();
            style.apply(&mut pixels, 2);
            pixels
        })
        .collect();
    for i in 0..outputs.len() {
        for j in i + 1..outputs.len() {
            assert_ne!(outputs[i], outputs[j]);
        }
    }
}

#[test]
fn older_scenes_default_to_original_and_styles_round_trip() {
    let scene: crate::scene::Scene = serde_json::from_str("{}").unwrap();
    assert_eq!(scene.render_style, RenderStyle::Original);
    for style in RenderStyle::ALL {
        let scene = crate::scene::Scene {
            render_style: style,
            ..scene.clone()
        };
        let restored: crate::scene::Scene =
            serde_json::from_str(&serde_json::to_string(&scene).unwrap()).unwrap();
        assert_eq!(restored, scene);
    }
}
