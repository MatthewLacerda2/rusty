use std::collections::BTreeMap;

use super::assemble::assemble;
use super::recipe::{BlockSel, PassKind, ShaderRecipe};
use super::validate::validate;
use crate::engine_shader_dir;

const MASK_DECL: &str = "@group(1) @binding(7) var t_mask: texture_2d<f32>;";

fn surface(ids: &[&str]) -> String {
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "t400".into(),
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
fn a_variant_without_a_mask_block_declares_no_mask() {
    let wgsl = surface(&["toon_ramp", "hit_flash"]);
    assert!(!wgsl.contains("t_mask"), "plain contract kept");
}

#[test]
fn mask_blocks_declare_the_slot_once_and_compose() {
    let wgsl = surface(&["dissolve", "detail_overlay", "hit_flash"]);
    assert_eq!(wgsl.matches(MASK_DECL).count(), 1, "{wgsl}");
    validate(engine_shader_dir(), &wgsl).expect("mask blocks compose in one chain");
}

#[test]
fn dissolve_amount_is_runtime_so_a_script_burns_the_surface_away() {
    let wgsl = surface(&["dissolve"]);
    assert!(wgsl.contains("srf_dissolve(lighting_color, in, shader_params.v[0].x"));
    assert!(wgsl.contains("discard;"));
}

#[test]
fn only_a_cutting_variant_gets_depth_entry_points_and_they_compose() {
    use super::assemble::{CUT_PREPASS, CUT_SHADOW};
    let wgsl = surface(&["hit_flash", "dissolve"]);
    let cut = "_ = srf_dissolve_cut(in, shader_params.v[";
    let (depth, ssr, overdraw) = (2, 1, 1);
    assert_eq!(wgsl.matches(cut).count(), depth + ssr + overdraw, "{wgsl}");
    let entries = validate(engine_shader_dir(), &wgsl).expect("cut entry points compose");
    for entry in [CUT_PREPASS, CUT_SHADOW, "vs_shadow", "fs_main"] {
        assert!(entries.iter().any(|e| e == entry), "{entry}: {entries:?}");
    }
    let plain = validate(engine_shader_dir(), &surface(&["toon_ramp"])).unwrap();
    assert!(!plain.iter().any(|e| e == CUT_PREPASS || e == CUT_SHADOW));
}

#[test]
fn a_scrolled_cut_moves_its_uvs_in_the_depth_passes_too() {
    let wgsl = surface(&["uv_scroll", "dissolve"]);
    let opened = "_raw: VertexOutput) {\n    var in = in_raw;\n    in.tex_coords = uv_uv_scroll(";
    // The prepass', the shadow's and the shed particles'.
    assert_eq!(wgsl.matches(opened).count(), 3, "{wgsl}");
    validate(engine_shader_dir(), &wgsl).expect("scrolled cut composes");
}

#[test]
fn a_uv_move_without_a_cut_gets_depth_entry_points_too() {
    use super::assemble::{CUT_PREPASS, CUT_SHADOW};
    let wgsl = surface(&["uv_scroll"]);
    assert!(!wgsl.contains("_ = srf_"), "no cut to run: {wgsl}");
    let entries = validate(engine_shader_dir(), &wgsl).expect("moved depth entries compose");
    for entry in [CUT_PREPASS, CUT_SHADOW] {
        assert!(entries.iter().any(|e| e == entry), "{entry}: {entries:?}");
    }
}
