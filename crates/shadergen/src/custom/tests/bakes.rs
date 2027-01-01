use super::{custom, module, recipe, runnable, PLAIN};
use crate::baked::{load_against, Baked};
use crate::rebake::tests::{copy_engine, engine_copy};
use crate::rebake::{refresh_against, Refresh};
use crate::recipe::{BlockSel, ParamValue, ShaderRecipe};

const BALL: &str = "// A lens.
struct Lens { detail: f32, at: vec2f }
const TURN = 6.2831853;
fn noise(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(12.9, 78.2))) * 43758.5); }
/* nested /* comment */ @fragment */
fn custom(color: vec4<f32>, frag: VertexOutput, glow: vec3<f32>, bend: f32) -> vec4<f32> {
    let mix = noise(frag.tex_coords) * sin(camera.time * TURN);
    let rim = 1.0 - saturate(dot(normalize(frag.world_normal), toward_eye(frag)));
    let mask = mapping::lookup(t_mask, s_mask, frag.tex_coords).r * material().roughness;
    var l: Lens;
    l.at = vec2f(rim * bend, 0.0);
    return vec4<f32>(scene_behind(l.at) + glow * (rim + mask) * mix, color.a);
}";

fn ball() -> BlockSel {
    let glow = ParamValue::Vector(vec![0.2, 0.5, 1.0]);
    custom(BALL, &[("bend", ParamValue::Scalar(0.1)), ("glow", glow)])
}

#[test]
fn it_reads_what_a_surface_block_can_and_assembles_the_same_bytes_twice() {
    let lens = recipe(vec![runnable("uv_scroll"), ball(), runnable("dissolve")]);
    let (wgsl, layout) = module(&lens).unwrap();
    assert_eq!(wgsl, module(&lens).unwrap().0);
    assert_eq!(&layout.names()[..2], ["custom.bend", "custom.glow"]);
    let glow = layout.resolve("custom.glow").unwrap();
    assert_eq!((glow.arity, &glow.default[..]), (3, &[0.2, 0.5, 1.0][..]));
    assert!(
        wgsl.contains("var t_mask"),
        "naming the mask asks for its slot"
    );
    let baked = |source| Baked {
        source,
        params: None,
    };
    assert!(baked(wgsl).animated(), "it reads the clock");
    let (plain, layout) = module(&recipe(vec![runnable("custom")])).unwrap();
    assert!(!plain.contains("t_mask") && !baked(plain).animated());
    assert!(layout.params.is_empty());
}

#[test]
fn a_clock_read_across_a_line_break_still_animates() {
    let code = PLAIN.replace("return c", "return c * camera . \n time");
    let (source, _) = module(&recipe(vec![custom(&code, &[])])).unwrap();
    let params = None;
    assert!(Baked { source, params }.animated());
}

#[test]
fn two_customs_keep_their_names_and_params_apart() {
    let two = recipe(vec![ball(), runnable("tint"), ball()]);
    let (_, layout) = module(&two).unwrap();
    let bends = [0, 2].map(|i| layout.resolve(&format!("custom.{i}.bend")).unwrap().slot);
    assert_ne!(bends[0], bends[1]);
    assert!(layout
        .resolve("custom.bend")
        .unwrap_err()
        .contains("ambiguous"));
}

#[test]
fn only_a_shader_that_reads_the_scene_behind_flags_the_copy() {
    let (_, layout) = module(&recipe(vec![ball()])).unwrap();
    let flag = layout.behind().expect("it reads the copy").slot;
    let drawn = |over| layout.pack_drawn(&Default::default(), over)[flag][0];
    assert_eq!((drawn(true), drawn(false)), (1.0, 0.0));
    let named = layout.names().iter().any(|n| n.contains("scene_behind"));
    assert!(!named && layout.resolve("engine.scene_behind").is_err());
    let (_, plain) = module(&recipe(vec![runnable("custom")])).unwrap();
    assert!(plain.behind().is_none());
}

#[test]
fn the_recipe_keeps_the_code_beside_its_params() {
    let json = recipe(vec![ball()]).to_json().unwrap();
    assert!(json.contains("\"code\": \"// A lens.\\n"), "{json}");
    assert!(!json.contains("<code>"), "{json}");
    let back: ShaderRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back, recipe(vec![ball()]));
    let tint = recipe(vec![runnable("tint")]).to_json().unwrap();
    assert!(!tint.contains("code"), "{tint}");
}

#[test]
fn a_changed_engine_shader_re_bakes_it_from_its_recipe() {
    let (root, engine) = engine_copy("custom");
    let out = root.join("out");
    let own = recipe(vec![ball()]);
    let wgsl = crate::bake_recipe(&own, &engine, out.to_str().unwrap()).unwrap();
    let wgsl = std::path::Path::new(&wgsl);
    assert_eq!(refresh_against(wgsl, &engine), Refresh::Current);
    let engine = copy_engine(&root.join("engine_v2"));
    let base = format!("{engine}/shader.wgsl");
    let changed = std::fs::read_to_string(&base).unwrap() + "\nconst NEW_ENGINE: u32 = 1u;\n";
    std::fs::write(&base, changed).unwrap();
    assert_eq!(refresh_against(wgsl, &engine), Refresh::Rebaked);
    let after = std::fs::read_to_string(wgsl).unwrap();
    assert!(after.contains("NEW_ENGINE") && after.contains("fn custom_0_noise("));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_player_keeps_the_baked_module_when_its_recipe_s_code_is_refused() {
    let (root, engine) = engine_copy("custom_player");
    std::fs::create_dir_all(&root).unwrap();
    let wgsl = root.join("own.wgsl");
    std::fs::write(&wgsl, "// as shipped\n").unwrap();
    let load = |code: &str| {
        let json = recipe(vec![custom(code, &[])]).to_json().unwrap();
        std::fs::write(crate::rebake::recipe_path(&wgsl), json).unwrap();
        load_against(&wgsl, &engine, false).unwrap().source
    };
    let lit = PLAIN.replace("return c", "return c * f32(lighting.num_dir_lights)");
    assert_eq!(load(&lit), "// as shipped\n");
    assert!(load(PLAIN).contains("fn custom_0_custom("));
    std::fs::remove_dir_all(&root).ok();
}
