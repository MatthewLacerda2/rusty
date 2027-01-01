use super::{material_data, surface_uniform};
use rusty_components::{BlendMode, MaterialAsset, RefractionModel, RenderMode, UvMapping};

fn glass() -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..MaterialAsset::default()
    }
}

#[test]
fn an_opaque_default_receives_shadows_and_nothing_else() {
    let u = surface_uniform(true, Some(&MaterialAsset::default()));
    assert_eq!(
        (u.receive_shadows, u.premultiply_diffuse, u.uses_opaque),
        (1, 0, 0)
    );
    assert_eq!(surface_uniform(true, None).receive_shadows, 1);
    let postpass = MaterialAsset {
        depth_postpass: true,
        ..MaterialAsset::default()
    };
    assert_eq!(
        surface_uniform(true, Some(&postpass)).depth_postpass,
        0,
        "glass only"
    );
}

#[test]
fn refraction_reads_the_copy_under_alpha_and_premultiply_only() {
    let planar = MaterialAsset {
        refraction_model: RefractionModel::Planar,
        thickness: 0.7,
        ..glass()
    };
    let u = surface_uniform(true, Some(&planar));
    assert_eq!(
        (u.uses_opaque, u.refraction_model, u.thickness),
        (1, 1, 0.7)
    );
    let thin = MaterialAsset {
        refraction_model: RefractionModel::Thin,
        ..planar.clone()
    };
    assert_eq!(
        surface_uniform(true, Some(&thin)).thickness,
        0.005,
        "HDRP's 5 mm"
    );
    let sphere = MaterialAsset {
        refraction_model: RefractionModel::Sphere,
        ..planar.clone()
    };
    let u = surface_uniform(true, Some(&sphere));
    assert_eq!((u.refraction_model, u.thickness), (3, 0.7));
    for (written, drawn) in [(f32::NAN, 0.0), (-1.0, 0.0), (f32::INFINITY, 10.0)] {
        let odd = MaterialAsset {
            thickness: written,
            ..sphere.clone()
        };
        assert_eq!(surface_uniform(true, Some(&odd)).thickness, drawn);
    }
    let additive = MaterialAsset {
        blend_mode: BlendMode::Additive,
        ..planar
    };
    let u = surface_uniform(true, Some(&additive));
    assert_eq!((u.uses_opaque, u.refraction_model), (0, 0));
}

#[test]
fn absorption_is_hdrps_coefficient_and_white_absorbs_nothing() {
    assert_eq!(
        surface_uniform(true, Some(&glass())).absorption,
        [0.0, 0.0, 0.0, 1.0],
        "w: the default thickness, the sky's absorption depth"
    );
    let murky = MaterialAsset {
        transmittance_color: [(-1.0f32).exp(), 1.0, 1.0],
        absorption_distance: 2.0,
        refraction_model: RefractionModel::Thin,
        thickness: 3.0,
        ..glass()
    };
    let u = surface_uniform(true, Some(&murky));
    assert_eq!(u.uses_opaque, 1, "absorbing reads the copy");
    assert!((u.absorption[0] - 0.5).abs() < 1e-3, "{:?}", u.absorption);
    assert_eq!(
        u.absorption[3], 3.0,
        "the sky depth is the thickness, Thin or not"
    );
}

#[test]
fn transmission_packs_colour_times_amount() {
    let leaf = MaterialAsset {
        transmission_color: [0.5, 1.0, 0.0],
        transmission: 0.5,
        ..MaterialAsset::default()
    };
    assert_eq!(
        surface_uniform(true, Some(&leaf)).transmission,
        [0.25, 0.5, 0.0, 0.5]
    );
}

#[test]
fn an_unlit_draw_blends_straight_and_skips_the_copy() {
    let murky = MaterialAsset {
        transmittance_color: [0.5, 0.5, 0.5],
        ..glass()
    };
    let u = surface_uniform(false, Some(&murky));
    assert_eq!((u.premultiply_diffuse, u.uses_opaque), (0, 0));
}

#[test]
fn only_a_transparent_material_packs_its_blend_mode() {
    let multiply = |render_mode| MaterialAsset {
        render_mode,
        blend_mode: BlendMode::Multiply,
        ..MaterialAsset::default()
    };
    let packed = |mode| surface_uniform(true, Some(&multiply(mode))).blend_mode;
    assert_eq!(packed(RenderMode::Opaque), 0);
    assert_eq!(packed(RenderMode::Cutout), 0);
    assert_eq!(packed(RenderMode::Transparent), 3);
}

#[test]
fn map_coordinates_pack_as_scale_offset_mode_and_repeats_per_metre() {
    let tiled = MaterialAsset {
        tiling: [4.0, 2.0],
        offset: [0.5, 0.25],
        uv_mapping: UvMapping::Triplanar,
        world_size: 2.0,
        blend_sharpness: 8.0,
        ..MaterialAsset::default()
    };
    let m = material_data(true, Some(&tiled)).mapping;
    assert_eq!(m.uv_st, [4.0, 2.0, 0.5, 0.25]);
    assert_eq!(
        (m.uv_mapping, m.world_scale, m.blend_sharpness),
        (2, 0.5, 8.0)
    );
    let wild = MaterialAsset {
        world_size: 0.0,
        blend_sharpness: 200.0,
        ..tiled
    };
    let m = material_data(true, Some(&wild)).mapping;
    assert_eq!(
        (m.world_scale, m.blend_sharpness),
        (100.0, 64.0),
        "clamped to the rows"
    );
    let plain = material_data(true, None).mapping;
    assert_eq!((plain.uv_st, plain.uv_mapping), ([1.0, 1.0, 0.0, 0.0], 0));
}
