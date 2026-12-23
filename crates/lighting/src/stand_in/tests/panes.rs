//! Surfaces a texel sees through, and the colours a mesh carries itself.

use std::sync::Arc;

use super::looks::near;
use super::*;
use crate::lightmap::{AlphaMap, BakeRun, Cutout, Paint, Skin};
use rusty_asset::sidecar::WrapMode;
use rusty_components::MaterialAsset;

const WALL: [f32; 3] = [0.8, 0.1, 0.1];
const PANE: Vec3 = Vec3::new(0.0, 0.2, 1.0);

/// A 4 m wall, and `gap` before it a sheet of `run` as large.
fn before_a_wall(gap: f32, run: BakeRun) -> BakeScene {
    let mut scene = Scene::new();
    coloured(&mut scene, Vec3::ZERO, Vec3::splat(4.0), WALL);
    let min = Vec3::new(0.0, 0.0, 4.0 + gap);
    coloured(&mut scene, min, min + Vec3::new(4.0, 4.0, 0.0), WALL);
    let mut piece = read(&scene);
    let sheet = &mut piece.meshes[1];
    let end = sheet.indices.len() as u32;
    sheet.runs = vec![BakeRun { end, ..run }];
    piece
}

fn front(piece: &BakeScene, gap: f32) -> [Vec3; 2] {
    bake(piece, 0.0).at(Vec3::new(1.5, 2.5, 4.0 + gap), Vec3::Z)
}

fn pane(opacity: f32, multiplies: bool) -> BakeRun {
    BakeRun {
        albedo: PANE,
        emissive: Vec3::new(0.0, 2.0, 0.0),
        occludes: false,
        skin: Skin::Pane {
            opacity,
            multiplies,
        },
        ..Default::default()
    }
}

#[test]
fn a_pane_covers_the_wall_as_far_as_it_is_opaque() {
    let wall = Vec3::from(WALL);
    // 1 mm: a decal.
    for gap in [0.001, 1.0] {
        for opacity in [0.0, 0.25, 1.0] {
            let [base, glow] = front(&before_a_wall(gap, pane(opacity, false)), gap);
            near(base, wall.lerp(PANE, opacity));
            near(glow, [0.0, 2.0, 0.0]);
        }
        let [base, _] = front(&before_a_wall(gap, pane(0.5, true)), gap);
        near(base, wall * Vec3::ONE.lerp(PANE, 0.5));
    }
}

#[test]
fn a_pane_over_nothing_shows_its_own_colour() {
    let mut piece = before_a_wall(1.0, pane(0.25, false));
    piece.meshes.remove(0);
    let [base, _] = bake(&piece, 0.0).at(Vec3::new(1.5, 2.5, 5.0), Vec3::Z);
    near(base, PANE);
}

#[test]
fn a_cutout_s_hole_shows_the_wall() {
    let run = |alpha: u8| {
        let map = AlphaMap::new((4, 4), WrapMode::Repeat, |_, _| alpha);
        let material = MaterialAsset::default();
        BakeRun {
            albedo: PANE,
            skin: Skin::Cut(Cutout::of(&material, Some(Arc::new(map)))),
            ..Default::default()
        }
    };
    near(front(&before_a_wall(1.0, run(0)), 1.0)[0], WALL);
    near(front(&before_a_wall(1.0, run(255)), 1.0)[0], PANE);
}

#[test]
fn a_mesh_s_vertex_colours_and_its_shader_s_paint_show() {
    let mut piece = before_a_wall(1.0, BakeRun::default());
    let sheet = &mut piece.meshes[1];
    sheet.colors = vec![[51, 102, 255, 255]; sheet.positions.len()];
    near(front(&piece, 1.0)[0], [0.2, 0.4, 1.0]);

    let sheet = &mut piece.meshes[1];
    let tris = sheet.indices.len() / 3;
    let drawn = vec![[PANE, Vec3::new(5.0, 0.0, 0.0)]; tris];
    sheet.runs[0].paint = Some(Arc::new(Paint::of(&vec![1; tris], &drawn)));
    sheet.runs[0].emissive = Vec3::X;
    let [base, glow] = front(&piece, 1.0);
    near(base, PANE);
    near(glow, [5.0, 0.0, 0.0]);
}

#[test]
fn a_broken_colour_is_black_not_a_hole_in_the_page() {
    let run = BakeRun {
        albedo: Vec3::NAN,
        emissive: Vec3::splat(f32::INFINITY),
        ..Default::default()
    };
    assert_eq!(front(&before_a_wall(1.0, run), 1.0), [Vec3::ZERO; 2]);
}
