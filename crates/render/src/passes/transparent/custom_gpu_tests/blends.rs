use rusty_components::{BlendMode, MaterialAsset, RefractionModel, RenderMode};

use super::{paned, renderer, shot, side, unlit, worn};

#[test]
fn gpu_its_alpha_is_the_opacity_over_what_is_behind_and_an_opaque_surface_ignores_it() {
    let Some(mut r) = renderer("alpha") else {
        return;
    };
    let bare = {
        let (mut scene, id) = paned(worn(None, RenderMode::Opaque));
        scene.world.transform_mut(id).unwrap().position.z = 50.0;
        side(&shot(&mut r, &scene).0, false)
    };
    for lit in [true, false] {
        let mut with = |mode, alpha| {
            let (mut scene, id) = paned(worn(Some("paint"), mode));
            if !lit {
                unlit(&mut scene, id);
            }
            let pane = scene.materials.get_mut("Pane").unwrap();
            pane.shader_params = [("custom.paint".to_owned(), vec![0.0, 0.0, 0.0, alpha])].into();
            side(&shot(&mut r, &scene).0, false)
        };
        let [clear, half, whole] = [0.0, 0.5, 1.0].map(|a| with(RenderMode::Transparent, a)[0]);
        assert!(
            (clear - bare[0]).abs() <= 1,
            "lit {lit}: {clear} against {bare:?}"
        );
        assert!(
            half < clear - 20 && half > 20 && whole <= 2,
            "lit {lit}: {half}, {whole}"
        );
        assert!(with(RenderMode::Opaque, 0.0)[0] <= 2, "lit {lit}");
    }
}

#[test]
fn gpu_a_function_that_returns_its_colour_changes_no_blend() {
    let Some(mut r) = renderer("blends") else {
        return;
    };
    let blends = [
        (BlendMode::Alpha, true),
        (BlendMode::Alpha, false),
        (BlendMode::Premultiply, true),
        (BlendMode::Additive, true),
        (BlendMode::Additive, false),
        (BlendMode::Multiply, true),
    ];
    for (blend_mode, preserve_specular) in blends {
        for refraction_model in [RefractionModel::None, RefractionModel::Planar] {
            let mut draw = |shader| {
                let pane = MaterialAsset {
                    blend_mode,
                    preserve_specular,
                    refraction_model,
                    alpha: 0.4,
                    emissive: [0.0, 0.0, 0.3],
                    ..worn(shader, RenderMode::Transparent)
                };
                shot(&mut r, &paned(pane).0).0
            };
            let (own, plain) = (draw(Some("plain")), draw(None));
            let off = own.iter().zip(&plain).map(|(a, b)| a.abs_diff(*b)).max();
            let what = format!("{blend_mode:?} {preserve_specular} {refraction_model:?}");
            assert!(off <= Some(1), "{what}: off by {off:?}");
        }
    }
}
