use std::collections::BTreeMap;

use super::assemble::assemble;
use super::recipe::{BlockSel, PassKind, ShaderRecipe};
use super::validate::validate;
use crate::engine_shader_dir;

const NEW: [&str; 4] = ["pulse_glow", "uv_scroll", "triplanar_detail", "hologram"];

fn surface(ids: &[&str]) -> String {
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "t401".into(),
        blocks: ids
            .iter()
            .map(|id| BlockSel {
                id: id.to_string(),
                params: BTreeMap::new(),
            })
            .collect(),
    };
    let base = std::fs::read_to_string(format!("{}/shader.wgsl", engine_shader_dir())).unwrap();
    assemble(&recipe, &base).unwrap()
}

#[test]
fn each_gameplay_block_composes_alone() {
    for id in NEW {
        validate(engine_shader_dir(), &surface(&[id])).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

#[test]
fn gameplay_blocks_compose_in_one_chain_with_the_mask_blocks() {
    let mut ids = NEW.to_vec();
    ids.extend(["dissolve", "hit_flash", "uv_scroll"]);
    validate(engine_shader_dir(), &surface(&ids)).expect("one chain composes");
}

#[test]
fn a_dissolve_alone_scrolled_or_twice_sheds_by_its_first_cut() {
    for ids in [
        &["dissolve"][..],
        &["uv_scroll", "dissolve"],
        &["dissolve", "dissolve"],
    ] {
        let wgsl = surface(ids);
        validate(engine_shader_dir(), &wgsl).unwrap_or_else(|e| panic!("{ids:?}: {e}"));
        let sheds = &wgsl[wgsl.find("fn fs_dust(").expect("its entry")..];
        let others = ids.iter().filter(|id| **id == "dissolve").count() - 1;
        assert_eq!(sheds.matches("_ = srf_dissolve_cut(").count(), others);
        let opened = sheds.find("cut_open = true").expect("the cut opens");
        assert!(sheds
            .rfind("_ = srf_dissolve_cut(")
            .is_none_or(|at| at < opened));
    }
    assert!(!surface(&["pulse_glow"]).contains("cut_open"));
}

#[test]
fn uv_scroll_moves_the_uvs_before_any_map_is_sampled() {
    let wgsl = surface(&["toon_ramp", "uv_scroll"]);
    let opened = "fn surface_color(in_raw: VertexOutput) -> vec4<f32> {\n    var in = in_raw;\n    in.tex_coords = uv_uv_scroll(in.tex_coords, in, uv_scroll_1_speed);";
    assert!(wgsl.contains(opened), "{wgsl}");
    let at = wgsl.find(opened).unwrap();
    assert!(
        !wgsl[at + 1..].contains("fn surface_color"),
        "only the surface colour function is opened"
    );
    assert!(wgsl[at..].contains("layers::base(surface_in(in))"));
    assert!(!wgsl.contains("uv_uv_scroll(srf_"));
    let ssr = "fn fs_ssr_transparent(in_raw: VertexOutput) -> @location(0) vec4<f32> {\n    var in = in_raw;";
    assert!(wgsl.contains(ssr), "SSR's translucent prepass scrolls too");
    assert!(wgsl.contains("srf_toon_ramp(lighting_color, in, toon_ramp_0_steps)"));
}

#[test]
fn without_a_uv_block_surface_color_is_untouched() {
    let wgsl = surface(&["pulse_glow", "hologram"]);
    assert!(!wgsl.contains("in_raw"));
    assert!(wgsl.contains("fn surface_color(in: VertexOutput)"));
}

#[test]
fn triplanar_reads_the_mask_slot_and_the_rest_do_not() {
    assert!(surface(&["triplanar_detail"]).contains("var t_mask"));
    assert!(!surface(&["pulse_glow", "uv_scroll", "hologram"]).contains("var t_mask"));
}
