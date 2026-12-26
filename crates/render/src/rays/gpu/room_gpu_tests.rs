//! A mesh is written once, at a place of its own, and no copy of it stays on the CPU.

use super::TRI_ROOM;
use crate::rays::grow_gpu_tests::step;
use crate::rays::trace_gpu_tests::{level_with, on_each_path};
use crate::rays::Path;
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

fn solid(scene: &mut Scene, kind: Primitive, x: f32) -> u32 {
    let id = create_entity(scene, "Joins", Some(kind));
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).unwrap().position = glam::Vec3::new(x, 1.0, 3.0);
    id
}

fn tree<'a>(r: &'a Renderer, scene: &Scene) -> &'a crate::rays::RayTree {
    &r.retained.scene(scene.id()).expect("extracted").rays
}

fn tris(r: &Renderer, scene: &Scene) -> wgpu::Buffer {
    let gpu = tree(r, scene).gpu.as_ref();
    gpu.expect("uploaded").tris.clone()
}

/// Its next frame, the hits held to its meshes' own; the mesh trees built, and growths.
fn joins(r: &mut Renderer, scene: &Scene) -> (u32, u32) {
    step(r, scene);
    let on_cpu = tree(r, scene).meshes.values().filter(|k| !k.is_placed());
    assert_eq!(on_cpu.count(), 0, "every mesh is the GPU's alone");
    let c = r.frame_counters;
    (c.ray_mesh_builds, c.ray_tree_growths)
}

#[test]
fn gpu_a_static_mesh_joins_in_place_and_grows_the_buffers_only_past_their_room() {
    on_each_path(|r| {
        for (room, growths) in [(None, [0, 0]), (Some(0), [1, 0])] {
            TRI_ROOM.set(room);
            let mut scene = level_with(true);
            assert_eq!(joins(r, &scene), (2, 0));
            let before = tris(r, &scene);
            // Two pieces, a frame apart.
            solid(&mut scene, Primitive::Sphere, 0.0);
            assert_eq!(joins(r, &scene), (1, growths[0]), "room {room:?}");
            assert_eq!(tris(r, &scene) == before, growths[0] == 0);
            solid(&mut scene, Primitive::Plane, 2.0);
            assert_eq!(joins(r, &scene), (0, growths[1]), "a mesh it holds");
        }
        TRI_ROOM.set(None);
    });
}

#[test]
fn gpu_a_mesh_that_left_gives_its_place_to_the_next_and_is_built_again_when_back() {
    on_each_path(|r| {
        let mut scene = level_with(true);
        let ball = solid(&mut scene, Primitive::Sphere, 0.0);
        joins(r, &scene);
        let end = |r: &Renderer, s: &Scene| tree(r, s).gpu.as_ref().unwrap().tri_space.end();
        let full = end(r, &scene);
        let mesh = scene.world.mesh(ball).unwrap().clone();
        for _ in 0..3 {
            scene.world.set_mesh(ball, None);
            r.gpu_meshes.remove(&crate::MeshId::from_mesh(&mesh));
            joins(r, &scene);
            assert!(end(r, &scene) < full);
            scene.world.set_mesh(ball, Some(mesh.clone()));
            assert_eq!(joins(r, &scene), (1, 0));
            assert_eq!(end(r, &scene), full, "no hole is left behind");
        }
    });
}

#[test]
fn gpu_buffers_mostly_room_are_made_smaller_where_no_node_holds_its_place() {
    TRI_ROOM.set(Some(0));
    on_each_path(|r| {
        let mut scene = level_with(true);
        let ball = solid(&mut scene, Primitive::Sphere, 0.0);
        joins(r, &scene);
        let before = tris(r, &scene).size();
        let mesh = crate::MeshId::from_mesh(&scene.world.mesh(ball).unwrap());
        scene.world.set_mesh(ball, None);
        r.gpu_meshes.remove(&mesh);
        assert_eq!(joins(r, &scene), (0, 0), "copied, not built");
        let smaller = tris(r, &scene).size() * 2 < before;
        assert_eq!(smaller, r.ray_path() == Path::Hardware);
    });
    TRI_ROOM.set(None);
}

#[test]
fn gpu_a_mover_over_roomy_buffers_leaves_the_statics_where_they_are() {
    on_each_path(|r| {
        TRI_ROOM.set(None);
        let mut scene = level_with(true);
        let ball = solid(&mut scene, Primitive::Sphere, 0.0);
        scene.world.set_static(ball, false);
        joins(r, &scene);
        let before = tris(r, &scene);
        TRI_ROOM.set(Some(0));
        assert!(tree(r, &scene).gpu.as_ref().unwrap().is_roomy());
        for x in [1.0, 2.0] {
            scene.world.transform_mut(ball).unwrap().position.x = x;
            assert_eq!(step(r, &scene).0, 0, "no static changed");
            assert_eq!(tris(r, &scene), before, "nor were the buffers replaced");
        }
        TRI_ROOM.set(None);
    });
}

#[test]
fn gpu_the_movers_top_has_no_slot_for_a_static_object() {
    on_each_path(|r| {
        let mut scene = level_with(true);
        for i in 0..200 {
            solid(&mut scene, Primitive::Box, i as f32 * 2.0);
        }
        let (_, _, movers) = step(r, &scene);
        let gpu = tree(r, &scene).gpu.as_ref().unwrap();
        if let Some(held) = &gpu.hardware {
            let [statics, moving] = held.tops.each_ref().map(|top| top.get().len());
            assert!(statics >= 200);
            assert!(moving < movers * 2 + 32, "{moving} slots, {movers} movers");
        }
    });
}
