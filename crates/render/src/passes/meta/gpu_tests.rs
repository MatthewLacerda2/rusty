//! A sheet's colours are what its shader draws in the dark, and what a white light adds.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

use crate::Renderer;
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::{Corner, Drawn, Sheet};
use rusty_scene::{create::create_entity, create::Primitive, Scene};
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir};

pub(super) type Params<'a> = &'a [(&'a str, &'a [f32])];

pub(super) fn bake(dir: &str, name: &str, blocks: &[(&str, Params)]) {
    let block = |&(id, params): &(&str, Params)| BlockSel {
        id: id.into(),
        params: (params.iter())
            .map(|(k, v)| (k.to_string(), ParamValue::Vector(v.to_vec())))
            .map(|(k, v)| match v {
                ParamValue::Vector(v) if v.len() == 1 => (k, ParamValue::Scalar(v[0])),
                v => (k, v),
            })
            .collect(),
    };
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.into(),
        blocks: blocks.iter().map(block).collect(),
    };
    bake_recipe(&recipe, engine_shader_dir(), dir).expect("bake succeeds");
}

pub(super) fn renderer(tag: &str) -> Option<(Renderer, String)> {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_meta_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.to_str().unwrap().to_owned();
    let mut r = crate::test_gpu::headless_or_skip(16, 16)?;
    r.surface_shaders.set_dirs(vec![dir.clone()]);
    Some((r, dir))
}

/// An entity a material, sheets of `sides` upright triangles 1 m a side, coloured `colors`.
pub(super) fn sheet(
    scene: &mut Scene,
    material: MaterialAsset,
    sides: &[u32],
    color: [u8; 4],
) -> Sheet {
    let entity = create_entity(scene, "Wall", Some(Primitive::Box));
    let key = scene.ensure_material_key(entity).unwrap();
    *scene.materials.get_mut(&key).unwrap() = material;
    let corner = |uv: Vec2| Corner {
        position: uv.extend(0.0),
        normal: Vec3::Z,
        uv,
        color,
    };
    Sheet {
        entity,
        slot: 0,
        corners: vec![[Vec2::ZERO, Vec2::X, Vec2::Y].map(corner); sides.len()],
        sides: sides.to_vec(),
    }
}

pub(super) fn named(shader: &str) -> MaterialAsset {
    MaterialAsset {
        base_color: [0.8, 0.4, 0.2],
        emissive: [0.0, 3.0, 1.0],
        shader: Some(shader.into()),
        vertex_colors: true,
        ..MaterialAsset::default()
    }
}

pub(super) fn close(got: Drawn, want: Drawn, what: &str) {
    for (got, want) in got.into_iter().zip(want) {
        let off = (got - want).abs().max_element();
        assert!(
            off < 4e-3 * want.max_element().max(1.0),
            "{what}: {got} against {want}"
        );
    }
}

#[test]
fn gpu_a_sheet_is_the_blocks_colour_unlit_and_what_white_light_adds() {
    let Some((mut r, dir)) = renderer("looks") else {
        return;
    };
    bake(&dir, "tinted", &[("tint", &[("color", &[0.5, 1.0, 0.0])])]);
    bake(
        &dir,
        "rimmed",
        &[("fresnel_rim", &[]), ("hologram", &[("line_freq", &[0.0])])],
    );
    bake(
        &dir,
        "pulsing",
        &[("pulse_glow", &[("color", &[2.0, 0.0, 0.0])])],
    );
    bake(
        &dir,
        "flashing",
        &[("hit_flash", &[("color", &[0.0, 0.0, 9.0])])],
    );
    bake(&dir, "burnt", &[("dissolve", &[("amount", &[2.0])])]);
    let (albedo, glow) = (Vec3::new(0.8, 0.4, 0.2), Vec3::new(0.0, 3.0, 1.0));
    let half = Vec3::new(0.5, 1.0, 0.0);
    let flash = MaterialAsset {
        shader_params: BTreeMap::from([("hit_flash.amount".into(), vec![1.0])]),
        ..named("flashing")
    };
    let unpainted = MaterialAsset {
        vertex_colors: false,
        ..named("not_there")
    };
    let cases = [
        (named("tinted"), [albedo * half, glow * half]),
        (named("rimmed"), [albedo * 0.25, glow * 0.25 + 0.6]),
        (named("pulsing"), [albedo, glow + Vec3::X]),
        (flash, [Vec3::ZERO, Vec3::Z * 9.0]),
        (named("burnt"), [Vec3::ZERO; 2]),
        (named("not_there"), [albedo, glow]),
        (unpainted, [albedo, glow]),
    ];
    let mut scene = Scene::new();
    let sheets: Vec<Sheet> = (cases.iter())
        .map(|(m, _)| {
            // A material that asks for none draws none.
            let color = [if m.vertex_colors { 255 } else { 9 }; 4];
            sheet(&mut scene, m.clone(), &[1, 5], color)
        })
        .collect();
    let drawn = r.draw_meta(&scene, &sheets);
    for ((material, want), got) in cases.iter().zip(drawn) {
        assert_eq!(got.len(), 16);
        let name = material.shader.as_deref().unwrap_or_default();
        got.into_iter().for_each(|d| close(d, *want, name));
    }
}
