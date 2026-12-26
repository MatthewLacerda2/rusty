//! A mover's mesh that arrives in a warm-up where only the surface cache traces.

use glam::Vec3;

use super::gpu_tests::warmed;
use super::Ready;
use crate::rays::gpu::TRI_ROOM;
use crate::rays::grow_gpu_tests::step;
use crate::rays::mesh::{Tri, TriUv};
use crate::rays::probe::{read, trace_tops};
use crate::rays::trace_gpu_tests::{level, on_each_path};
use crate::rays::Path;
use crate::Renderer;
use rusty_components::PostProcessingComponent;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

fn mover(scene: &mut Scene, kind: Primitive, at: Vec3) -> u32 {
    let id = create_entity(scene, "Mover", Some(kind));
    scene.world.transform_mut(id).unwrap().position = at;
    id
}

/// The static level and a moving capsule, the only object of its mesh.
fn cached() -> (Scene, u32) {
    let mut scene = level();
    let camera = scene.add_entity("Camera".into());
    let mut volume = PostProcessingComponent::default();
    (volume.ssr.active, volume.surface_cache.active) = (false, true);
    scene.world.set_post_processing(camera, Some(volume));
    let capsule = mover(&mut scene, Primitive::Capsule, Vec3::new(6.0, 1.0, 6.0));
    (scene, capsule)
}

fn is_hit(r: &mut Renderer, scene: &Scene, id: u32) -> bool {
    let at = scene.world.transform(id).unwrap().position;
    let down = [(at + Vec3::Y * 4.0, Vec3::NEG_Y, 10.0)];
    let hit = trace_tops(r, scene, &down, true)[0].0;
    let rs = r.retained.scene(scene.id()).expect("extracted");
    let slot = rs.objects().find(|&(o, _)| o == id).map(|(_, o)| o.slot);
    hit.is_some() && hit.map(|h| h.slot) == slot
}

fn all_placed(r: &Renderer, scene: &Scene) -> bool {
    let rays = &r.retained.scene(scene.id()).expect("extracted").rays;
    rays.meshes.len() == 3 && rays.meshes.values().all(|k| k.is_placed())
}

/// What the buffers of triangles and UVs hold, without their free end.
fn geometry(r: &Renderer, scene: &Scene) -> [Vec<u8>; 2] {
    let rays = &r.retained.scene(scene.id()).expect("extracted").rays;
    let gpu = rays.gpu.as_ref().expect("uploaded");
    let roots = gpu.roots.values().flatten();
    let held = roots.map(|root| root.tri + root.tris).max().unwrap() as usize;
    let sized = [
        (&gpu.tris, size_of::<Tri>()),
        (&gpu.uvs, size_of::<TriUv>()),
    ];
    sized.map(|(b, item)| read(r, b)[..held * item].to_vec())
}

#[test]
fn gpu_a_mover_s_mesh_warmed_for_the_cache_alone_is_written_once_and_outlives_a_growth() {
    on_each_path(|r| {
        TRI_ROOM.set(Some(0));
        // The second load's meshes are in the first's buffers.
        let mut kept = Vec::new();
        for held in [0, 3] {
            let (mut scene, capsule) = cached();
            warmed(r, &scene);
            let trees = &r.retained.ray_meshes.trees;
            assert_eq!(trees.len(), 3, "the plane, the box, the mover's capsule");
            let lent = trees.values().filter(|t| matches!(t, Ready::Held { .. }));
            let hardware = r.ray_path() == Path::Hardware;
            assert_eq!(lent.count(), if hardware { held } else { 0 });
            assert_eq!(step(r, &scene), (1, 1, 1), "the first traced frame");
            assert_eq!(r.frame_counters.ray_mesh_builds, 0, "the capsule's neither");
            assert!(all_placed(r, &scene), "no copy left on the CPU");
            assert!(is_hit(r, &scene, capsule));
            let full = geometry(r, &scene);
            mover(&mut scene, Primitive::Sphere, Vec3::new(1.0, 1.0, 6.0));
            assert_eq!(step(r, &scene), (0, 1, 2), "a sphere joins");
            let c = r.frame_counters;
            assert_eq!((c.ray_mesh_builds, c.ray_tree_growths), (1, 1));
            assert!(is_hit(r, &scene, capsule));
            let grown = geometry(r, &scene);
            let copied = full.iter().zip(&grown).all(|(a, b)| b.starts_with(a));
            assert!(copied, "what they held is in the grown buffers");
            kept.push(scene);
        }
        TRI_ROOM.set(None);
    });
}
