use glam::Vec3;

use super::gpu_tests::{close, named, renderer, sheet};
use rusty_components::{MaterialAsset, RenderMode};
use rusty_scene::Scene;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir};

#[test]
fn gpu_a_bake_draws_the_author_s_function_over_a_black_scene() {
    let Some((mut r, dir)) = renderer("custom") else {
        return;
    };
    for (name, body) in [
        (
            "behind",
            "vec4<f32>(c.rgb * 0.5 + scene_behind(vec2<f32>(0.1)), c.a)",
        ),
        ("half", "vec4<f32>(c.rgb, c.a * 0.5)"),
    ] {
        let block = BlockSel {
            id: "custom".into(),
            params: Default::default(),
        };
        let code =
            format!("fn custom(c: vec4<f32>, in: VertexOutput) -> vec4<f32> {{ return {body}; }}");
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.into(),
            blocks: vec![block.with_code(&code)],
        };
        bake_recipe(&recipe, engine_shader_dir(), &dir).expect("bake succeeds");
    }
    let (albedo, glow) = (Vec3::new(0.8, 0.4, 0.2), Vec3::new(0.0, 3.0, 1.0));
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..named("half")
    };
    let cases = [
        (named("behind"), 0.5, "the scene behind is black"),
        (named("half"), 1.0, "opaque: its opacity is ignored"),
        (glass, 0.5, "glass: it casts what it draws"),
    ];
    let mut scene = Scene::new();
    for (material, share, what) in cases {
        let one = sheet(&mut scene, material, &[1], [255; 4]);
        for drawn in r.draw_meta(&scene, &[one]).remove(0) {
            close(drawn, [albedo * share, glow * share], what);
        }
    }
}
