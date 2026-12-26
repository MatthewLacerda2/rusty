use std::collections::BTreeMap;

use super::Baked;
use crate::assemble::assemble;
use crate::bake::base_source;
use crate::blocks::{catalog, Stage};
use crate::engine_shader_dir;
use crate::recipe::{BlockSel, PassKind, ShaderRecipe};

fn baked(ids: &[&str]) -> Baked {
    let blocks = ids.iter().map(|id| BlockSel {
        id: (*id).into(),
        params: BTreeMap::new(),
    });
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "look".into(),
        blocks: blocks.collect(),
    };
    let base = base_source(PassKind::Surface, engine_shader_dir()).unwrap();
    let source = assemble(&recipe, &base).unwrap();
    Baked {
        source,
        params: None,
    }
}

#[test]
fn a_surface_is_animated_when_a_block_reads_the_clock() {
    for id in ["tint", "fresnel_rim", "dissolve", "hit_flash"] {
        assert!(!baked(&[id]).animated(), "{id} holds still");
    }
    let moving = ["uv_scroll", "uv_scroll_stripes", "pulse_glow", "hologram"];
    for id in moving.into_iter().chain(["vertex_waves", "detail_overlay"]) {
        assert!(baked(&["tint", id]).animated(), "{id} moves");
    }
}

#[test]
fn a_shadow_is_still_when_neither_the_clock_nor_the_eye_can_change_it() {
    for id in ["impostor", "dissolve", "tint"] {
        assert!(baked(&[id]).casts_still(), "{id}");
    }
    for ids in [
        &["plant_sway"][..],
        &["impostor", "vertex_waves"],
        &["dissolve", "uv_scroll"],
    ] {
        assert!(!baked(ids).casts_still(), "{ids:?}");
    }
    for block in catalog(PassKind::Surface) {
        let clocked = block.helper.contains("time") || block.call.contains("time");
        assert_eq!(baked(&[block.id]).casts_still(), !clocked, "{}", block.id);
        let cut = block.cut.is_some() || block.stage == Stage::Uv;
        let eyed = ["toward_eye", "camera_pos"]
            .iter()
            .any(|e| block.helper.contains(e));
        assert!(
            !(cut && eyed),
            "{}: its shadow would follow the camera",
            block.id
        );
    }
}

#[test]
fn every_surface_block_that_names_the_time_is_animated() {
    for block in catalog(PassKind::Surface) {
        let clocked = block.helper.contains("time") || block.call.contains("time");
        let animated = clocked || block.stage == Stage::Vertex;
        assert_eq!(baked(&[block.id]).animated(), animated, "{}", block.id);
    }
}
