use glam::Vec3;

use super::{entity_probe_sh, SH_FOR_RAY_MESH};
use crate::ibl::cubemap_capture::CaptureMode;
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::Scene;

#[test]
fn a_static_mesh_reads_probes_only_at_scale_in_lightmap_zero() {
    let mut scene = Scene::new();
    scene.probes.add_probe(Vec3::ZERO);
    let id = scene.add_entity("Wall".to_string());
    scene
        .world
        .set_mesh(id, primitive_mesh_component(Primitive::Box));
    let runtime = CaptureMode::default();
    let use_sh = |scene: &Scene| entity_probe_sh(scene, id, Vec3::ZERO, &runtime).0;
    assert_eq!(use_sh(&scene), 1, "a dynamic mesh reads them");
    scene.world.set_static(id, true);
    assert_eq!(use_sh(&scene), 0, "a lightmapped static one doesn't");
    scene.world.mesh_mut(id).unwrap().scale_in_lightmap = 0.0;
    assert_eq!(use_sh(&scene), 1, "at scale 0 it reads probes, as in Unity");
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    (mesh.scale_in_lightmap, mesh.receive_gi) = (1.0, rusty_components::ReceiveGi::LightProbes);
    drop(mesh);
    assert_eq!(use_sh(&scene), 1, "Receive GI: Light Probes reads them too");
    let bake = CaptureMode {
        static_only: true,
        ..runtime
    };
    let in_bake = entity_probe_sh(&scene, id, Vec3::ZERO, &bake).0;
    assert_eq!(in_bake, 0, "a bake capture never reads its own probes");
}

#[test]
fn a_lightmapped_mesh_s_ray_mesh_takes_the_probes_it_does_not() {
    let mut scene = Scene::new();
    let probe = scene.probes.add_probe(Vec3::ZERO);
    scene.probes.probes_mut()[probe].sh.coeffs[0] = [0.5; 3];
    let id = scene.add_entity("Tree".to_string());
    let mut mesh = primitive_mesh_component(Primitive::Box).unwrap();
    mesh.ray_mesh = Some("Sphere".into());
    scene.world.set_mesh(id, Some(mesh));
    scene.world.set_static(id, true);
    let of = |scene: &Scene, static_only| {
        let capture = CaptureMode {
            static_only,
            ..CaptureMode::default()
        };
        entity_probe_sh(scene, id, Vec3::ZERO, &capture)
    };
    let (flag, sh) = of(&scene, false);
    assert_eq!((flag, sh[0][0]), (SH_FOR_RAY_MESH, 0.5));
    assert_eq!(of(&scene, true).0, 0, "a bake capture never reads them");
    scene.world.mesh_mut(id).unwrap().scale_in_lightmap = 0.0;
    assert_eq!(of(&scene, false).0, 1, "one that reads them itself");
    scene.world.mesh_mut(id).unwrap().scale_in_lightmap = 1.0;
    scene.probes.clear();
    assert_eq!(of(&scene, false).0, 0, "no probes: the ambient");
}
