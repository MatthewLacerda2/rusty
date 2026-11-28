//! Two baked pieces loaded additively, each binding its own PVS.

use std::sync::Arc;

use glam::Vec3;

use super::fixture::{baked, nearest, ROOM_1, ROOM_2};
use super::OcclusionBinding;
use rusty_lighting::occlusion::bake_occlusion;
use rusty_scene::runtime::renumber::Moves;
use rusty_scene::{Despawn, Scene};

/// Far enough that neither piece's grid reaches the other.
pub(super) const APART: Vec3 = Vec3::new(100.0, 0.0, 0.0);

/// `piece`'s entities join `world` as the loaded scene `path`, moved by `offset`, then into
/// a shifted World as `Scene.Load`'s additive path does.
pub(super) fn join(world: &mut Scene, piece: &Scene, offset: Vec3, path: &str) -> u32 {
    let ids = piece.world.ids().to_vec();
    let moves = Moves::past(ids.iter().copied(), world.world.next_id());
    let mut roots = Vec::new();
    for id in ids {
        let mut entity = piece.world.entity_document(id).expect("live");
        assert!(
            entity.parent_id.is_none(),
            "the fixture's entities are roots"
        );
        entity.id = moves.to(id);
        entity.transform.position += offset;
        roots.push(entity.id);
        world.world.insert_entity(entity);
    }
    world.world.bump_next_id(moves.next_id());
    world.join_shifted(&roots);
    let settings = world.settings();
    world.join_loaded(
        Some("a.scene".into()),
        path.into(),
        settings,
        &roots,
        <_>::default(),
    )
}

/// Piece A (the World's, baked) and piece B at `offset`, baked while active, A active again.
pub(super) fn two_pieces(offset: Vec3) -> (Scene, u32) {
    let mut world = baked();
    let b = join(&mut world, &baked(), offset, "b.scene");
    world.set_active_scene(b);
    let data = bake_occlusion(&world, 4).0.expect("b occludes");
    *world.occlusion = Some(Arc::new(data));
    world.set_active_scene(0);
    (world, b)
}

fn unload(world: &mut Scene, handle: u32) {
    world.unload_scene(handle).expect("another stays");
    for root in world.take_pending_destroys() {
        world.despawn_batch(&world.destroy_set(root), Despawn::TornDown);
    }
}

/// Whether a camera at `eye` hides the prop nearest `at` through some scene's PVS.
fn hidden(pvs: &OcclusionBinding, world: &Scene, eye: Vec3, at: Vec3) -> bool {
    let prop = nearest(world, "Prop0", at);
    let rows = pvs.row(eye, u32::MAX);
    rows.is_some_and(|rows| pvs.hides(&rows, prop))
}

#[test]
fn each_piece_culls_its_own_objects_from_its_own_cells() {
    let (world, b) = two_pieces(APART);
    let pvs = OcclusionBinding::bound(&world);
    let handles: Vec<u32> = pvs.state().iter().map(|(h, _)| *h).collect();
    assert_eq!(handles, [0, b], "one binding a loaded scene");
    assert!(pvs.state().iter().all(|(_, s)| s.0), "both usable");
    let far = ROOM_2 - Vec3::Y * 1.5;
    assert!(
        hidden(&pvs, &world, ROOM_1, far),
        "A's cells hide A's far prop"
    );
    let (eye, far_b) = (ROOM_1 + APART, far + APART);
    assert!(hidden(&pvs, &world, eye, far_b), "B's cells hide B's");
    assert!(
        !hidden(&pvs, &world, eye, far),
        "outside A's grid: none of A culled"
    );
}

#[test]
fn unloading_a_neighbour_leaves_a_pieces_culling_on() {
    let far = ROOM_2 - Vec3::Y * 1.5;
    for gone in ["b", "a"] {
        let (mut world, b) = two_pieces(APART);
        let mut pvs = OcclusionBinding::bound(&world);
        let (handle, offset) = match gone {
            "b" => (b, Vec3::ZERO),
            _ => (0, APART),
        };
        unload(&mut world, handle);
        pvs.forget();
        pvs.refresh(&world);
        assert_eq!(pvs.state().len(), 1, "{gone} unloaded: its binding went");
        let (_, state) = &pvs.state()[0];
        assert!(state.0, "{gone} unloaded: the other's PVS stays usable");
        let (eye, at) = (ROOM_1 + offset, far + offset);
        assert!(
            hidden(&pvs, &world, eye, at),
            "{gone} unloaded: still culls"
        );
    }
}

#[test]
fn a_pieces_pvs_never_hides_another_scenes_object() {
    let (mut world, b) = two_pieces(APART);
    // B's PVS swapped for A's: every id it names, every print, is A's object.
    world.set_active_scene(b);
    let a_pvs = world.pvs_sets()[0].1.as_ref().map(Arc::clone);
    *world.occlusion = a_pvs;
    world.set_active_scene(0);
    let pvs = OcclusionBinding::bound(&world);
    let far = nearest(&world, "Prop0", ROOM_2 - Vec3::Y * 1.5);
    let (a, b) = (&pvs.sets[0], &pvs.sets[1]);
    let row = |s: &super::ScenePvs| s.row(ROOM_1, u32::MAX);
    assert!(
        row(a).is_some_and(|r| a.hides(r, far)),
        "A's own PVS culls it"
    );
    let through_b = row(b).is_some_and(|r| b.hides(r, far));
    assert!(!through_b, "B's PVS hid A's object");
    assert!(
        !b.occludes(far) && b.state().2.is_empty(),
        "none of A's is B's"
    );
}
