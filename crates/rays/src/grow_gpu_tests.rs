use glam::Vec3;

use super::fixtures::{rays, Fixture};
use super::gpu::{LIMIT, TRI_ROOM};
use super::packed::Packed;
use super::top::Header;
use super::walk::trace_closest;
use super::Path;
use crate::fixtures::{level, level_with};
use crate::probe::read;
use crate::rig::Rig;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// What the moving group walks, read back from the GPU.
fn on_gpu(r: &Rig, scene: &Scene) -> Packed {
    let tree = r.tree(scene);
    let g = tree.gpu.as_ref().expect("uploaded");
    let all = [
        &g.moving_header,
        &g.nodes,
        &g.tris,
        &g.uvs,
        &g.instances,
        &g.faces,
    ];
    let [header, nodes, tris, uvs, instances, faces] =
        all.map(|b| read((&r.gpu.device, &r.gpu.queue), b));
    Packed {
        header: bytemuck::pod_read_unaligned::<Header>(&header[..16]),
        nodes: bytemuck::pod_collect_to_vec(&nodes),
        tris: bytemuck::pod_collect_to_vec(&tris),
        uvs: bytemuck::pod_collect_to_vec(&uvs),
        instances: bytemuck::pod_collect_to_vec(&instances),
        faces: bytemuck::pod_collect_to_vec(&faces),
    }
}

/// A frame of SSR with the moving top: what its GPU copy hits, or its structures where the
/// hardware traces, equals what a fresh packing hits; returns (static top rebuilds, moving
/// top rebuilds, moving objects).
pub(super) fn step(r: &mut Rig, scene: &Scene) -> (u32, u32, usize) {
    r.built = Default::default();
    r.extract_scene(scene);
    r.take_rays(scene, Some(u32::MAX)).expect("fits");
    let tree = r.tree(scene);
    let count = tree.moving_count();
    let packed = r.packed_rays(scene);
    let c = r.built;
    let mut eyes = Fixture::one(0, glam::Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(7.0, 3.0, 7.0));
    let rays = rays(&eyes, 400);
    let walk = |p: &Packed| -> Vec<_> {
        let hits = rays
            .iter()
            .map(|&(o, d, reach)| trace_closest(p, o, d, reach));
        hits.collect()
    };
    let got = match r.path() {
        Path::Shader => walk(&on_gpu(r, scene)),
        Path::Hardware => {
            let hits = r.trace(scene, &rays, true).into_iter();
            hits.map(|(hit, _)| hit).collect()
        }
    };
    for (want, got) in walk(&packed).into_iter().zip(got) {
        let [want, got] = [want, got].map(|h| h.map(|h| (h.slot, h.t)));
        let near = |(a, b): ((u32, f32), (u32, f32))| a.0 == b.0 && (a.1 - b.1).abs() < 1e-4;
        let same = want.zip(got).map_or(want.is_none() && got.is_none(), near);
        assert!(same, "the GPU's tree hits {got:?}, a fresh one {want:?}");
    }
    (c.statics, c.movers, count)
}

/// A sphere, a mesh no other object has, moving at (6, 1, 6), and a ray down onto it.
fn sphere(scene: &mut Scene) -> (u32, [(Vec3, Vec3, f32); 1]) {
    let id = create_entity(scene, "Ball", Some(Primitive::Sphere));
    scene.world.transform_mut(id).unwrap().position = Vec3::new(6.0, 1.0, 6.0);
    (id, [(Vec3::new(6.0, 5.0, 6.0), Vec3::NEG_Y, 10.0)])
}

/// A ray down onto the lowest stair, a static box.
const STAIR: [(Vec3, Vec3, f32); 1] = [(Vec3::new(3.0, 5.0, 0.0), Vec3::NEG_Y, 10.0)];

#[test]
fn gpu_a_new_mesh_is_appended_in_place_and_grows_the_buffers_only_past_their_room() {
    Rig::on_each_path(appended_in_place);
}

fn appended_in_place(r: &mut Rig) {
    for (room, growths) in [(None, 0), (Some(0), 1)] {
        TRI_ROOM.set(room);
        let mut scene = level_with(true);
        assert_eq!(step(r, &scene), (1, 1, 9), "a first build");
        let (ball, down) = sphere(&mut scene);
        assert_eq!(step(r, &scene), (0, 1, 10), "its mesh joins: room {room:?}");
        assert_eq!(r.built.growths, growths, "room {room:?}");
        let hit = r.trace(&scene, &down, true)[0].0;
        assert_eq!(
            hit.map(|h| h.slot),
            Some(Rig::slot(ball)),
            "the ball is hit"
        );
        assert!(r.trace(&scene, &STAIR, false)[0].1, "and the static stair");
        assert_eq!(step(r, &scene), (0, 0, 10), "nothing more");
        assert_eq!(r.built.growths, 0);
    }
    TRI_ROOM.set(None);
}

#[test]
fn gpu_a_tree_refused_for_a_moving_object_recovers_once_it_is_gone() {
    let Some(mut r) = Rig::or_skip() else {
        return;
    };
    TRI_ROOM.set(Some(0));
    let mut scene = level();
    step(&mut r, &scene);
    let tree = r.tree(&scene);
    let gpu = tree.gpu.as_ref().expect("uploaded");
    LIMIT.set(gpu.buffers().iter().map(|b| b.size()).max());
    let (ball, _) = sphere(&mut scene);
    r.extract_scene(&scene);
    let refused = r.take_rays(&scene, Some(u32::MAX)).is_none();
    assert!(refused, "the ball's triangles pass the lowered limit");
    scene.world.despawn(ball);
    r.extract_scene(&scene);
    let taken = r.take_rays(&scene, Some(u32::MAX)).is_some();
    LIMIT.set(None);
    TRI_ROOM.set(None);
    assert!(taken, "without the ball it fits again");
    assert!(r.trace(&scene, &STAIR, true)[0].1, "and statics are hit");
}
