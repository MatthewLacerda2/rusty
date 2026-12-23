//! What a bake lacks that a frame has: an eye, a camera's feed, the frame's own bindings.

use std::f32::consts::TAU;
use std::rc::Rc;

use glam::{Quat, Vec3};

use super::gpu_tests::{bake, close, named, renderer, sheet};
use rusty_asset::MapRef;
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::Sheet;
use rusty_scene::Scene;

/// A module changed by hand, with no recipe to bake it again from.
fn edit(dir: &str, name: &str, from: &str, to: &str) {
    let path = format!("{dir}/{name}.wgsl");
    let baked = std::fs::read_to_string(&path).unwrap();
    assert!(baked.contains(from), "{name} has no {from:?}");
    std::fs::remove_file(format!("{dir}/{name}.recipe.json")).unwrap();
    std::fs::write(&path, baked.replace(from, to)).unwrap();
}

/// A unit vector dotted with itself often rounds above 1. WGSL leaves a negative base's `pow`
/// undefined, and lavapipe's hides it: this one shows it on every adapter.
const STRICT_POW: &str = "fn strict_pow(x: f32, y: f32) -> f32 {
    return select(pow(abs(x), y), 1000.0, x < 0.0);
}
fn srf_";

#[test]
fn gpu_a_rim_adds_nothing_whichever_way_the_surface_faces() {
    let Some((mut r, dir)) = renderer("facing") else {
        return;
    };
    let still: &[(&str, &[f32])] = &[("line_freq", &[0.0])];
    bake(&dir, "rimmed", &[("fresnel_rim", &[]), ("hologram", still)]);
    edit(&dir, "rimmed", "let rim = pow(", "let rim = strict_pow(");
    let path = format!("{dir}/rimmed.wgsl");
    let strict = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, strict.replacen("fn srf_", STRICT_POW, 1)).unwrap();
    let mut scene = Scene::new();
    let mut sheet = sheet(&mut scene, named("rimmed"), &[1; 720], [255; 4]);
    for (i, corners) in sheet.corners.iter_mut().enumerate() {
        let turn = i as f32 / 360.0 * TAU;
        let tilt = if i < 360 { 0.0 } else { 0.7 };
        let normal = Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt) * Vec3::Z;
        corners.iter_mut().for_each(|c| c.normal = normal);
    }
    let m = named("rimmed");
    let [albedo, glow] = [m.base_color, m.emissive].map(Vec3::from);
    let want = [albedo * 0.25, glow * 0.25 + 0.6];
    for (i, drawn) in r.draw_meta(&scene, &[sheet])[0].iter().enumerate() {
        close(*drawn, want, &format!("normal {i}"));
    }
}

/// The feed of a renderer an editor lends, and one no frame drew, bake alike.
#[test]
fn gpu_a_map_with_no_picture_to_read_is_white() {
    let Some((mut r, dir)) = renderer("feeds") else {
        return;
    };
    bake(&dir, "plain", &[("tint", &[("color", &[1.0; 3])])]);
    let black = image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]));
    let path = rusty_test_support::temp::dir().join("rusty_meta_black.png");
    black.save(&path).unwrap();
    let drawn_feed = r.load_texture(&MapRef::from(path.to_str().unwrap()));
    r.gpu_textures
        .insert(MapRef::from("rt:lent"), Rc::clone(&drawn_feed));
    let mut scene = Scene::new();
    let maps = ["rt:lent", "rt:cam1", "not_there.png"];
    let sheets: Vec<Sheet> = (maps.iter())
        .map(|&map| {
            let map = Some(MapRef::from(map));
            let screen = MaterialAsset {
                base_color_map: map.clone(),
                emissive_map: map.clone(),
                occlusion_map: map,
                emissive: [4.0; 3],
                ..named("plain")
            };
            sheet(&mut scene, screen, &[4], [255; 4])
        })
        .collect();
    let albedo = Vec3::from(named("plain").base_color);
    for (map, drawn) in maps.iter().zip(r.draw_meta(&scene, &sheets)) {
        (drawn.into_iter()).for_each(|d| close(d, [albedo, Vec3::splat(4.0)], map));
    }
}

/// `emissive_boost` reads the emissive map whether or not the material sets one.
#[test]
fn gpu_a_map_never_set_is_the_checkerboard_a_frame_draws() {
    let Some((mut r, dir)) = renderer("unset") else {
        return;
    };
    let boost: &[(&str, &[f32])] = &[("color", &[1.0; 3]), ("strength", &[4.0])];
    bake(&dir, "boosted", &[("emissive_boost", boost)]);
    let mut scene = Scene::new();
    let sheets = [None, Some("not_there.png")].map(|map| {
        let wall = MaterialAsset {
            emissive: [0.0; 3],
            emissive_map: map.map(MapRef::from),
            ..named("boosted")
        };
        sheet(&mut scene, wall, &[4], [255; 4])
    });
    let drawn = r.draw_meta(&scene, &sheets);
    let albedo = Vec3::from(named("boosted").base_color);
    // `create_default_checkerboard_texture`'s two cells, linear, times the strength.
    let [dark, light] = [[28, 30, 42], [52, 45, 78]]
        .map(|cell| Vec3::from(cell.map(|b| (b as f32 / 255.0).powf(2.2) * 4.0)));
    for &[lit, glow] in &drawn[0] {
        close([lit, Vec3::ZERO], [albedo, Vec3::ZERO], "unset");
        let within = glow.cmpge(dark * 0.8) & glow.cmple(light * 1.2);
        assert!(within.all(), "unset: {glow}, not in {dark} to {light}");
    }
    for d in &drawn[1] {
        close(*d, [albedo, Vec3::splat(4.0)], "missing");
    }
}

#[test]
fn gpu_a_module_that_reads_what_only_a_frame_binds_bakes_as_the_standard_shader() {
    let Some((mut r, dir)) = renderer("frame_only") else {
        return;
    };
    let mut scene = Scene::new();
    let reads = [
        ("sunny", "vec3<f32>(lighting.diffuse_wrap)"),
        ("placed", "objects[0].model_matrix[0].xyz"),
    ];
    let sheets = reads.map(|(name, read)| {
        bake(&dir, name, &[("tint", &[("color", &[0.5; 3])])]);
        let look = "return c * color";
        edit(&dir, name, look, &format!("{look} + {read}"));
        assert_ne!(
            r.surface_shaders.pipeline_id(&r.device, Some(name)),
            0,
            "a frame draws {name}"
        );
        sheet(&mut scene, named(name), &[2], [255; 4])
    });
    let m = named("");
    let want = [m.base_color, m.emissive].map(Vec3::from);
    for drawn in r.draw_meta(&scene, &sheets) {
        drawn.into_iter().for_each(|d| close(d, want, "standard"));
    }
}
