//! Each loaded scene's PVS after a floating-origin shift: its cells stay in authored space and
//! are read at `World + offset`, so the shifted camera culls what it culled before. The binding
//! is kept across the shift: a static near authored zero loses low bits when moved 1024 m, so
//! a bind after the shift reads its print as changed.

use glam::{IVec3, Vec3};

use super::fixture::{baked, nearest, ROOM_1, ROOM_2};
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
