//! Each loaded scene's PVS after a floating-origin shift: its cells stay in authored space and
//! are read at `World + offset`, so the shifted camera culls what it culled before, and a PVS
//! bound after any number of shifts still matches its statics (`occlusion::Rebased`).

use glam::{IVec3, Vec3};

use super::fixture::{baked, nearest, ROOM_1, ROOM_2};
use super::pieces_tests::{join, two_pieces, APART};
use super::OcclusionBinding;
use rusty_scene::Scene;

fn hidden(pvs: &OcclusionBinding, world: &Scene, eye: Vec3, at: Vec3) -> bool {
    let prop = nearest(world, "Prop0", at);
    let rows = pvs.row(eye, u32::MAX);
    rows.is_some_and(|rows| pvs.hides(&rows, prop))
}

#[test]
fn a_shifted_world_culls_through_each_scenes_pvs_as_before() {
    let mut world = baked();
    let far = ROOM_2 - Vec3::Y * 1.5;
    let mut kept = OcclusionBinding::bound(&world);
    assert!(hidden(&kept, &world, ROOM_1, far), "culls before the shift");
    let by = world.shift_origin(IVec3::new(1, 0, -2));
    kept.refresh(&world);
    let eye = ROOM_1 + by;
    assert!(kept.state().iter().all(|(_, s)| s.0), "usable");
    assert!(
        hidden(&kept, &world, eye, far + by),
        "culls at the shifted place"
    );
    let rows = kept.row(eye, u32::MAX).expect("in the grid");
    let (lo, hi) = kept.cells_at(&rows, eye).next().expect("a cell");
    assert!(lo.cmple(eye).all() && hi.cmpge(eye).all(), "{lo} {hi}");
}

/// Every bound PVS usable, each with every baked object matched (a scene with none passes).
fn all_matched(pvs: &OcclusionBinding, world: &Scene) -> bool {
    let sets = world.pvs_sets();
    let baked = |h: u32| {
        let set = sets.iter().find(|(s, _)| *s == h).expect("bound");
        set.1.as_deref().map_or(0, |d| d.objects.len())
    };
    (pvs.state().into_iter()).all(|(h, s)| baked(h) == 0 || (s.0 && s.2.len() == baked(h)))
}

#[test]
fn a_rebind_after_a_shift_and_an_additive_join_keeps_culling_on() {
    let mut world = baked();
    world.shift_origin(IVec3::new(29, 0, -5));
    let piece = baked();
    join(&mut world, &piece, APART, "b.scene");
    let mut pvs = OcclusionBinding::bound(&world);
    pvs.forget();
    pvs.refresh(&world);
    assert!(all_matched(&pvs, &world), "{:?}", pvs.state());
    assert!(pvs.stale().is_none(), "no stale-bake warning");
    let by = -world.loaded.origin.offset_f32();
    let far = ROOM_2 - Vec3::Y * 1.5;
    assert!(hidden(&pvs, &world, ROOM_1 + by, far + by), "still culls");
}

#[test]
fn every_scenes_pvs_rebinds_after_many_shifts_there_and_back() {
    let (mut world, _) = two_pieces(APART);
    for steps in [
        IVec3::new(29, 0, -5),
        IVec3::new(3, 0, 7),
        IVec3::new(-40, 0, 1),
    ] {
        world.shift_origin(steps);
        let pvs = OcclusionBinding::bound(&world);
        assert!(
            all_matched(&pvs, &world),
            "after {steps}: {:?}",
            pvs.state()
        );
    }
    let back = -world.loaded.origin.steps();
    world.shift_origin(back);
    assert!(all_matched(&OcclusionBinding::bound(&world), &world));
}
