//! Texels whose surface is not straight behind them.

use rusty_asset::texture_import::bc7_srgb_texels;

use super::looks::{near, share, shown};
use super::texels::{two_boxes, GREEN, RED};
use super::*;

const BLUE: [f32; 3] = [0.1, 0.1, 0.9];

/// A simplified mesh cuts under a ridge: the ridge shows, not the floor further in.
#[test]
fn a_surface_just_outside_the_stand_in_shows() {
    let mut scene = two_boxes();
    let mut geometry = geometry(&read(&scene), &share(1.0)).expect("a stand-in");
    let (min, max) = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(4.0, 5.0, 4.0));
    coloured(&mut scene, min, max, BLUE);
    for v in &mut geometry.vertices {
        v.position.y = if v.position.y > 2.0 { 4.7 } else { 0.0 };
    }
    let looks = shown(&read(&scene), geometry);
    near(looks.at(Vec3::new(2.0, 4.7, 2.0), Vec3::Y)[0], BLUE);
    near(looks.at(Vec3::new(10.0, 4.7, 2.0), Vec3::Y)[0], GREEN);
}

#[test]
fn a_gap_shows_nothing_past_the_stand_in_s_own_back() {
    let mut scene = two_boxes();
    let geometry = geometry(&read(&scene), &share(0.0)).expect("a stand-in");
    let (min, max) = (Vec3::new(0.0, 0.0, -10.0), Vec3::new(12.0, 4.0, -9.0));
    coloured(&mut scene, min, max, BLUE);
    // Nearer than the red front, and it faces up.
    let (min, max) = (Vec3::new(4.0, 2.0, 0.0), Vec3::new(8.0, 2.0, 4.0));
    coloured(&mut scene, min, max, BLUE);
    let looks = shown(&read(&scene), geometry);
    near(looks.at(Vec3::new(5.6, 2.4, 4.0), Vec3::Z)[0], RED);
}

/// The floor alone of the red box: its sides face nothing of it.
#[test]
fn a_side_no_surface_faces_shows_the_nearest_one() {
    let mut piece = read(&two_boxes());
    let geometry = geometry(&piece, &share(1.0)).expect("a stand-in");
    piece.meshes.truncate(1);
    let mesh = &mut piece.meshes[0];
    let up = |t: &&[u32]| {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        (b - a).cross(c - a).y > 0.0
    };
    let kept: Vec<u32> = (mesh.indices.chunks_exact(3).filter(up))
        .flatten()
        .copied()
        .collect();
    assert_eq!(kept.len(), 6);
    (mesh.runs[0].end, mesh.indices) = (6, kept);
    let looks = shown(&piece, geometry);
    near(looks.at(Vec3::new(2.0, 1.0, 4.0), Vec3::Z)[0], RED);
}

#[test]
fn an_atlas_edge_is_a_power_of_two_a_page_can_have() {
    let edge = |atlas_edge| {
        let settings = StandInSettings {
            atlas_edge,
            ..share(1.0)
        };
        settings.edge()
    };
    assert_eq!([0, 100, 256, u32::MAX].map(edge), [32, 128, 256, 4096]);
    let piece = read(&two_boxes());
    let odd = StandInSettings {
        atlas_edge: 100,
        ..share(1.0)
    };
    let g = geometry(&piece, &odd).expect("a stand-in");
    let atlas = atlas(&piece, &g, &odd, 4, &BakeProgress::default());
    assert_eq!(atlas.expect("never cancelled").edge, 128);
}

/// Where an `f32` steps by 1 mm; a core inside would show where the wall is missed.
#[test]
fn a_box_far_from_the_world_s_centre_keeps_its_colour() {
    let far = Vec3::new(16_000.0, 0.0, -16_000.0);
    let mut scene = Scene::new();
    let (min, max) = (Vec3::splat(0.3), Vec3::splat(4.7));
    coloured(&mut scene, far + min, far + max, RED);
    coloured(&mut scene, far + 1.0, far + 4.0, BLUE);
    let looks = bake(&read(&scene), 0.0);
    for texel in bc7_srgb_texels(looks.atlas.edge, &looks.atlas.base[0]) {
        near(texel, RED);
    }
}
