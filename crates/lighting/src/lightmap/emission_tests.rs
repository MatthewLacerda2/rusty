//! A Transparent run emits what its blend draws: a premultiplied one adds its emission whole.

use super::run_tests::{library, panel};
use super::BakeScene;
use rusty_components::BlendMode::{Additive, Alpha, Multiply, Premultiply};
use rusty_components::RenderMode;

#[test]
fn a_transparent_run_emits_what_its_blend_draws() {
    let emitted = |render_mode, blend_mode, preserve_specular| {
        let mut scene = library();
        let m = scene.materials.get_mut("glass").unwrap();
        (m.render_mode, m.blend_mode) = (render_mode, blend_mode);
        m.preserve_specular = preserve_specular;
        panel(&mut scene, Some(&["glass"]));
        BakeScene::gather(&scene, &|_, _| None).meshes[0].runs[0]
            .emissive
            .x
    };
    for (blend, preserved, faded) in [
        (Alpha, 1.0, 0.5),
        (Additive, 1.0, 0.5),
        (Premultiply, 1.0, 1.0),
        (Multiply, 0.5, 0.5),
    ] {
        let glass = |preserve| emitted(RenderMode::Transparent, blend, preserve);
        assert_eq!((glass(true), glass(false)), (preserved, faded), "{blend:?}");
        assert_eq!(emitted(RenderMode::Opaque, blend, false), 1.0, "{blend:?}");
    }
}
