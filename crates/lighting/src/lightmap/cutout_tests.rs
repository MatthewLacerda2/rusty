//! Light comes through a Cutout's holes and stops at what is left of it, and only that emits.

use std::sync::Arc;

use glam::{Vec2, Vec3};

use super::pane_tests::{ceiling, lit, near};
use super::rays::Rays;
use super::*;
use rusty_asset::sidecar::WrapMode;
use rusty_components::{MaterialAsset, UvMapping};

fn map(w: u32, h: u32, alpha: &[u8]) -> Arc<AlphaMap> {
    let at = |x, y| alpha[(y * w + x) as usize];
    Arc::new(AlphaMap::new((w, h), WrapMode::Repeat, at))
}

/// A wide sheet at 2 m whose map repeats `tiling` times across it.
fn sheet(map: Option<Arc<AlphaMap>>, tiling: f32) -> BakeMesh {
    let m = MaterialAsset {
        tiling: [tiling; 2],
        ..MaterialAsset::default()
    };
    let mut mesh = ceiling(50.0, 2.0, Vec3::ZERO);
    mesh.uvs = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    mesh.runs[0].skin = Skin::Cut(Cutout::of(&m, map));
    mesh
}

fn under(meshes: Vec<BakeMesh>, sky: f32) -> BakeScene {
    BakeScene {
        meshes,
        sky: Vec3::splat(sky).into(),
        ..Default::default()
    }
}

/// Columns 0.1 m wide, far finer than the sheet's height.
#[test]
fn a_half_clipped_sheet_lets_half_the_sky_through() {
    let open = lit(&under(Vec::new(), 1.0));
    let half = lit(&under(vec![sheet(Some(map(2, 1, &[255, 0])), 500.0)], 1.0));
    near(half.0.indirect, open.0.indirect * 0.5, "texel");
    near(half.1, open.1 * 0.5, "probe");
}

/// 0.1 m from a lamp's ray to the next column over.
#[test]
fn a_lamp_shines_through_a_hole_and_not_beside_it() {
    let sheet = sheet(Some(map(2, 1, &[255, 0])), 500.0);
    let rays = Rays::of(&under(vec![sheet], 0.0));
    let up = |x: f32| rays.reaching(0, Vec3::new(x, 0.0, 0.03), Vec3::Y, (1e-4, 5.0));
    let seen = |x: f32| rays.closest(Vec3::new(x, 0.0, 0.03), Vec3::Y, 1e-4, 5.0);
    let (solid, hole) = (0.05, 0.15);
    assert_eq!((up(solid), up(hole)), (Vec3::ZERO, Vec3::ONE));
    assert!(seen(solid).is_some() && seen(hole).is_none());
}

#[test]
fn only_what_is_left_of_a_glowing_sheet_emits() {
    let glow = |clipped: bool, half: f32| {
        let mut m = sheet(clipped.then(|| map(2, 1, &[255, 0])), 10.0 * half);
        for p in &mut m.positions {
            (p.x, p.z) = (p.x * half / 50.0, p.z * half / 50.0);
        }
        m.runs[0].emissive = Vec3::splat(3.0);
        lit(&under(vec![m], 0.0))
    };
    for half in [0.4, 5.0] {
        let (whole, cut) = (glow(false, half), glow(true, half));
        near(cut.0.indirect, whole.0.indirect * 0.5, "texel");
        near(cut.1, whole.1 * 0.5, "probe");
    }
}

#[test]
fn a_vertex_alpha_below_the_cutoff_clips_without_a_map() {
    let mut m = sheet(None, 1.0);
    let clear = [255, 255, 255, 0];
    m.runs[0].vertex_colors = true;
    m.colors = vec![clear, [255; 4], [255; 4], clear];
    let rays = Rays::of(&under(vec![m], 0.0));
    let up = |x: f32| rays.reaching(0, Vec3::new(x, 0.0, 0.0), Vec3::Y, (1e-4, 5.0));
    assert_eq!((up(-10.0), up(10.0)), (Vec3::ONE, Vec3::ZERO));
}

#[test]
fn a_world_mapping_reads_the_map_by_position() {
    for (mapping, solid, hole) in [
        (UvMapping::Planar, 0.5, 1.5),
        (UvMapping::Triplanar, 0.5, 1.5),
    ] {
        let m = MaterialAsset {
            uv_mapping: mapping,
            world_size: 2.0,
            ..MaterialAsset::default()
        };
        let mut mesh = ceiling(50.0, 2.0, Vec3::ZERO);
        mesh.runs[0].skin = Skin::Cut(Cutout::of(&m, Some(map(2, 1, &[255, 0]))));
        let mut wall = mesh.clone();
        // Upright, facing z: triplanar reads it by x and y.
        for p in &mut wall.positions {
            *p = Vec3::new(p.x, p.z, 2.0);
        }
        let rays = Rays::of(&under(vec![mesh], 0.0));
        let up = |x: f32| rays.reaching(0, Vec3::new(x, 0.0, 0.3), Vec3::Y, (1e-4, 5.0));
        assert_eq!(
            (up(solid), up(hole)),
            (Vec3::ZERO, Vec3::ONE),
            "{mapping:?}"
        );
        if mapping == UvMapping::Triplanar {
            let rays = Rays::of(&under(vec![wall], 0.0));
            let on = |x: f32| rays.reaching(0, Vec3::new(x, 0.3, 0.0), Vec3::Z, (1e-4, 5.0));
            assert_eq!((on(solid), on(hole)), (Vec3::ZERO, Vec3::ONE), "a wall");
        }
    }
}
