//! `LodLevel` on a mesh with generated levels.

use glam::Vec3;

use super::tests::{NO_GROUP, TINTS};
use crate::lod::mesh_levels::fixture::{balls, eye, shot, view, SIDE};
use crate::test_gpu::headless_or_skip;
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::view_mode::ViewMode;

/// The tint at the middle of the picture: a level, or [`NONE`].
fn tint(px: &[u8]) -> usize {
    let at = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
    let near = |t: &[u8; 3]| t.iter().zip(&px[at..]).all(|(a, b)| a.abs_diff(*b) < 12);
    let all = TINTS
        .iter()
        .chain(&[[230, 210, 60], [230, 70, 70], NO_GROUP]);
    let found = all.copied().position(|t| near(&t));
    found.unwrap_or_else(|| panic!("{:?} is no tint", &px[at..at + 3]))
}

const NONE: usize = 5;

#[test]
fn gpu_lod_level_tints_a_mesh_by_the_generated_level_drawn() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for fixed in [false, true] {
        let (mut scene, ids) = balls(&[Vec3::ZERO]);
        scene.world.set_static(ids[0], fixed);
        scene.cameras.view_modes.set(None, ViewMode::LOD_LEVEL);
        let mut view = view(&r);
        for (level, wanted) in [(0, 0), (1, 1), (2, 2), (3, 3), (-1, 0)] {
            scene.world.mesh_mut(ids[0]).unwrap().force_mesh_lod = level;
            let (px, _) = shot(&mut r, &mut view, (&scene, &eye(1.5)), 1.0);
            assert_eq!(tint(&px), wanted, "static {fixed}, held to {level}");
        }
        let (px, c) = shot(&mut r, &mut view, (&scene, &eye(30.0)), 1.0);
        assert!(c.mesh_lod_draws == 1 && (1..=4).contains(&tint(&px)));
        // A group's own level wins: its second, whatever the mesh's.
        let level = |renderers, screen_height| LodLevel {
            screen_height,
            renderers,
            ..Default::default()
        };
        let group = scene.add_entity("Group".into());
        let lod = LodGroupComponent {
            levels: vec![level(vec![], 0.9), level(vec![ids[0]], 0.0)],
            size: 2.0,
            ..Default::default()
        };
        scene.world.set_lod_group(group, Some(lod));
        scene.world.mesh_mut(ids[0]).unwrap().force_mesh_lod = 3;
        let (px, _) = shot(&mut r, &mut view, (&scene, &eye(6.0)), 1.0);
        assert_eq!(tint(&px), 1, "static {fixed}: the group's");
        scene.world.set_lod_group(group, None);
        scene.world.mesh_mut(ids[0]).unwrap().lods = None;
        scene.world.mesh_mut(ids[0]).unwrap().revision = rusty_components::MeshRevision::next();
        let (px, _) = shot(&mut r, &mut view, (&scene, &eye(6.0)), 1.0);
        assert_eq!(tint(&px), NONE, "static {fixed}: no levels");
    }
}
