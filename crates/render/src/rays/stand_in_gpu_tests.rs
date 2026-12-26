//! A mesh's ray mesh: what the tree holds of it, and that nothing draws it.

use glam::{Quat, Vec3};

use super::grow_gpu_tests::step;
use super::probe::{trace, trace_tops};
use crate::scene::fixture_frame;
use crate::Renderer;
use rusty_components::mesh::MeshData;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode, ShadowCasting};
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::Scene;

/// A 1 m box of leaves over the origin, which no ray hits.
fn leaves() -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let cut = MaterialAsset {
        render_mode: RenderMode::Cutout,
        ..Default::default()
    };
    scene.materials.insert("leaves".into(), cut);
    let id = create_entity(&mut scene, "Tree", Some(Primitive::Box));
    let worn = MaterialComponent::new("leaves".to_string());
    scene.world.set_material(id, Some(worn));
    scene.world.set_static(id, true);
    (scene, id)
}

fn name(scene: &mut Scene, id: u32, spec: Option<&str>) {
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    mesh.ray_mesh = spec.map(str::to_string);
}

/// How far a ray straight down from `at` goes, in the static tree or both.
fn down(r: &mut Renderer, scene: &Scene, at: Vec3, movers: bool) -> Option<f32> {
    r.extract_scene(scene);
    let ray = [(at, Vec3::NEG_Y, 50.0)];
    let hit = match movers {
        true => trace_tops(r, scene, &ray, true),
        false => trace(r, scene, &ray),
    };
    hit[0].0.map(|h| h.t)
}

fn slab(top: f32) -> MeshData {
    let y = top;
    MeshData {
        positions: vec![
            [-1.0, y, -1.0],
            [-1.0, y, 1.0],
            [1.0, y, 1.0],
            [1.0, y, -1.0],
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    }
}

const OVER: Vec3 = Vec3::new(0.1, 10.0, 0.2);

#[test]
fn gpu_rays_hit_the_named_shape_as_it_is_edited_and_none_without_a_name() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, id) = leaves();
    assert_eq!(down(&mut r, &scene, OVER, false), None, "leaves alone");
    scene.define_mesh("slab", slab(2.0)).unwrap();
    name(&mut scene, id, Some("slab"));
    assert_eq!(down(&mut r, &scene, OVER, false), Some(8.0));
    assert_eq!(r.ray_traced_objects(), 1);
    scene.define_mesh("slab", slab(3.0)).unwrap();
    assert_eq!(down(&mut r, &scene, OVER, false), Some(7.0), "redefined");
    scene.world.transform_mut(id).unwrap().position = Vec3::new(5.0, 1.0, 0.0);
    let there = OVER + Vec3::X * 5.0;
    assert_eq!(down(&mut r, &scene, there, false), Some(6.0), "it follows");
    let up = [(there - Vec3::Y * 9.0, Vec3::Y, 50.0)];
    assert_eq!(trace(&mut r, &scene, &up)[0].0, None, "from inside, out");
    scene.world.set_active(id, false);
    assert_eq!(down(&mut r, &scene, there, false), None, "hidden");
    scene.world.set_active(id, true);
    name(&mut scene, id, Some("absent"));
    assert_eq!(down(&mut r, &scene, there, false), None, "no such mesh yet");
    scene.define_mesh("absent", slab(4.0)).unwrap();
    assert_eq!(down(&mut r, &scene, there, false), Some(5.0), "made since");
    name(&mut scene, id, None);
    assert_eq!(down(&mut r, &scene, there, false), None, "as before it");
    assert_eq!(r.ray_traced_objects(), 0, "whatever room it keeps");
    let kept = r.packed_rays(&scene).unwrap();
    assert!(kept.instances.is_empty());
}

#[test]
fn gpu_a_mover_and_a_skinned_mesh_carry_theirs_in_the_moving_top() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, id) = leaves();
    scene.define_mesh("slab", slab(2.0)).unwrap();
    name(&mut scene, id, Some("slab"));
    scene.world.set_static(id, false);
    assert_eq!(down(&mut r, &scene, OVER, false), None, "no static");
    assert_eq!(down(&mut r, &scene, OVER, true), Some(8.0));
    assert_eq!(r.ray_traced_objects(), 1, "a mover");
    scene.define_mesh("slab", slab(3.0)).unwrap();
    assert_eq!(down(&mut r, &scene, OVER, true), Some(7.0), "redefined");
    scene.world.transform_mut(id).unwrap().position.y = 1.0;
    assert_eq!(down(&mut r, &scene, OVER, true), Some(6.0), "moved");
    assert_eq!(step(&mut r, &scene).2, 1);
    scene.world.mesh_mut(id).unwrap().pose_palette = vec![glam::Mat4::IDENTITY];
    assert_eq!(down(&mut r, &scene, OVER, true), Some(6.0), "skinned");
}

/// The same frame, draws, uploads and shadows with it and without.
#[test]
fn gpu_a_ray_mesh_is_never_drawn_nor_casts() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, id) = leaves();
    let ground = create_entity(&mut scene, "Ground", Some(Primitive::Plane));
    scene.world.set_static(ground, true);
    let mut t = scene.world.transform_mut(ground).unwrap();
    (t.position, t.scale) = (Vec3::NEG_Y * 0.5, Vec3::splat(4.0));
    drop(t);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(0.5, -1.0, -0.4).normalize());
    scene.world.transform_mut(sun).unwrap().rotation = turn;
    // Its shape takes the probes; the leaves, static and lightmapped by default, do not.
    let probe = scene.probes.add_probe(Vec3::ZERO);
    scene.probes.probes_mut()[probe].sh.coeffs[0] = [3.0, 0.0, 0.0];
    fixture_frame(&mut r, &scene); // makes what the first frame alone does
    let (plain, without) = fixture_frame(&mut r, &scene);
    let meshes = r.gpu_meshes.len();
    scene.define_mesh("slab", slab(1.5)).unwrap();
    name(&mut scene, id, Some("slab"));
    let (named, with) = fixture_frame(&mut r, &scene);
    assert!(plain == named, "the frame changed");
    assert_eq!(with.draw_calls, without.draw_calls);
    assert_eq!(with.triangles, without.triangles);
    assert_eq!(r.gpu_meshes.len(), meshes, "none uploaded");
    assert_eq!(down(&mut r, &scene, OVER, false), Some(8.5), "rays hit it");
    scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::Off;
    let (unshadowed, _) = fixture_frame(&mut r, &scene);
    assert!(plain != unshadowed, "the frame shows the shadow");
}
