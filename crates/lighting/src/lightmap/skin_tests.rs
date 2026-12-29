//! What a material's render mode, alpha and maps make of a run.

use std::cell::Cell;
use std::sync::Arc;

use glam::Vec3;

use super::run_tests::panel;
use super::*;
use rusty_asset::sidecar::WrapMode;
use rusty_asset::MapRef;
use rusty_components::{BlendMode, MaterialAsset, RenderMode};
use rusty_scene::Scene;

fn average(_: &MapRef, encoding: MapEncoding) -> Option<Vec3> {
    let alpha = encoding == MapEncoding::Alpha;
    Some(Vec3::splat(if alpha { 0.5 } else { 1.0 }))
}

/// `holes.png` has some, `solid.png` none, and any other cannot be read.
fn alpha(map: &MapRef) -> Option<Arc<AlphaMap>> {
    let least = match map.as_str() {
        "holes.png" => 0,
        "solid.png" => 200,
        _ => return None,
    };
    let at = move |x, _| if x == 0 { least } else { 255 };
    Some(Arc::new(AlphaMap::new((4, 4), WrapMode::Repeat, at)))
}

/// The run `under` draws, `over` layered on it.
fn layers(under: MaterialAsset, over: Option<MaterialAsset>) -> BakeRun {
    let mut scene = Scene::new();
    let mut slots = vec!["under"; 2];
    scene.materials.insert("under".into(), under);
    if let Some(over) = over {
        scene.materials.insert("over".into(), over);
        slots.push("over");
    }
    panel(&mut scene, Some(&slots));
    let maps = MapReads {
        average: &average,
        alpha: &alpha,
        kept: &|_, _, _| Some(Vec3::splat(0.25)),
    };
    BakeScene::gather_with(&scene, maps).meshes[0].runs[1].clone()
}

fn glass(alpha: f32, blend_mode: BlendMode) -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha,
        blend_mode,
        ..MaterialAsset::default()
    }
}

fn cutout(map: Option<&str>) -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Cutout,
        base_color_map: map.map(MapRef::from),
        ..MaterialAsset::default()
    }
}

#[test]
fn a_transparent_material_takes_its_alpha_of_the_light_behind_it() {
    let mapped = MaterialAsset {
        base_color_map: Some("a.png".into()),
        ..glass(0.8, BlendMode::Alpha)
    };
    let cases = [
        (glass(0.8, BlendMode::Alpha), 0.8, false),
        (glass(0.8, BlendMode::Premultiply), 0.8, false),
        (glass(0.8, BlendMode::Multiply), 0.8, true),
        (glass(0.8, BlendMode::Additive), 0.0, false),
        (mapped, 0.4, false),
        (glass(7.0, BlendMode::Alpha), 1.0, false),
    ];
    for (m, want, multiplied) in cases {
        let run = layers(m, None);
        let Skin::Pane {
            opacity,
            multiplies,
        } = run.skin
        else {
            panic!("{run:?}");
        };
        assert!((opacity - want).abs() < 1e-6, "{opacity} vs {want}");
        assert_eq!(multiplies, multiplied);
        assert_eq!((run.occludes, run.tints()), (false, want > 0.0));
    }
    let nan = layers(glass(f32::NAN, BlendMode::Alpha), None);
    assert!(!nan.tints(), "a broken alpha tints nothing");
}

#[test]
fn a_cutout_has_holes_only_where_its_map_dips_below_the_cutoff() {
    let cut = |m| matches!(layers(m, None).skin, Skin::Cut(_));
    assert!(cut(cutout(Some("holes.png"))));
    for map in [Some("solid.png"), Some("unreadable.png"), None] {
        assert!(!cut(cutout(map)), "{map:?}");
    }
}

#[test]
fn of_two_layers_the_more_solid_one_decides() {
    let (hole, solid) = (cutout(Some("holes.png")), MaterialAsset::default());
    let pane = |a| glass(a, BlendMode::Alpha);
    let is_cut = |r: &BakeRun| r.occludes && matches!(r.skin, Skin::Cut(_));
    let is_solid = |r: &BakeRun| r.occludes && matches!(r.skin, Skin::Solid);
    assert!(is_solid(&layers(hole.clone(), Some(solid.clone()))));
    assert!(is_solid(&layers(solid.clone(), Some(hole.clone()))));
    assert!(is_solid(&layers(pane(0.3), Some(solid))));
    assert!(is_cut(&layers(pane(0.3), Some(hole.clone()))));
    assert!(is_cut(&layers(hole, Some(pane(0.3)))));
    for (a, b) in [(0.3, 0.7), (0.7, 0.3)] {
        let run = layers(pane(a), Some(pane(b)));
        assert!((run.skin.opacity() - 0.7).abs() < 1e-6, "{run:?}");
    }
}

/// A quarter of `holes.png` is clipped. The rays leave out that area themselves.
#[test]
fn a_cutout_is_as_bright_as_what_is_left_of_its_maps() {
    let glowing = |map| MaterialAsset {
        emissive: [4.0; 3],
        emissive_map: Some("glow.png".into()),
        ..cutout(Some(map))
    };
    let cut = layers(glowing("holes.png"), None);
    assert_eq!((cut.albedo.x, cut.emissive.x), (0.25, 1.0), "{cut:?}");
    let whole = layers(glowing("unreadable.png"), None);
    assert_eq!(
        (whole.albedo.x, whole.emissive.x),
        (1.0, 4.0),
        "a map without an alpha is read whole"
    );
    let wall = MaterialAsset::default;
    for (under, over) in [
        (wall(), glowing("holes.png")),
        (glowing("holes.png"), wall()),
    ] {
        let run = layers(under, Some(over));
        assert_eq!(run.emissive.x, 0.75, "on a solid layer: {run:?}");
    }
}

#[test]
fn a_map_larger_than_a_bake_keeps_the_share_of_its_holes() {
    let read = Cell::new(0);
    let far_side = |x: u32, _| {
        read.set(read.get() + 1);
        if x < 2100 {
            255
        } else {
            0
        }
    };
    let map = AlphaMap::new((3000, 2), WrapMode::Repeat, far_side);
    assert_eq!((map.width, map.height, read.get()), (1024, 2, 2048));
    let holes = map.texels.iter().filter(|&&a| a == 0).count() as f32;
    assert!((holes / 2048.0 - 0.3).abs() < 0.01, "{holes}");
}

/// White vertices that only fade: an opaque surface reads no alpha, so its colours stay out.
#[test]
fn a_vertex_alpha_reaches_the_surfaces_that_read_it() {
    let cases = RenderMode::ALL.map(|m| [(m, false), (m, true)]);
    for (mode, asks) in cases.into_iter().flatten() {
        let mut scene = Scene::new();
        let m = MaterialAsset {
            render_mode: mode,
            vertex_colors: asks,
            ..MaterialAsset::default()
        };
        scene.materials.insert("m".into(), m);
        let id = panel(&mut scene, Some(&["m"]));
        let mut mesh = (*scene.world.mesh(id).unwrap()).clone();
        let mut vertices = mesh.vertices.to_vec();
        vertices[2].color[3] = 9;
        vertices[2].tex_coords = [0.25, 0.5];
        mesh.vertices = vertices.into();
        scene.world.set_mesh(id, Some(mesh));
        let baked = BakeScene::gather(&scene, &|_, _| None).meshes.remove(0);
        let read = mode != RenderMode::Opaque;
        assert_eq!(baked.color_at(2)[3] == 9, read && asks, "{mode:?} {asks}");
        assert_eq!(
            baked.uvs.len(),
            if baked.runs[0].occludes && read { 8 } else { 0 }
        );
        assert_eq!(
            matches!(baked.runs[0].skin, Skin::Cut(_)),
            mode == RenderMode::Cutout && asks,
            "nothing it reads cuts it"
        );
    }
}
