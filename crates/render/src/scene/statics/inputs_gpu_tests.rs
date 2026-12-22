use glam::Vec3;

use super::tests::{holds, rows, solids, statics};
use crate::ibl::reflection_probes::gpu_tests::cube_file;
use crate::scene::fixture::{eye, frame, RES};
use crate::Renderer;
use rusty_components::{LightProbeProxyVolumeComponent, LodGroupComponent, LodLevel, ReceiveGi};
use rusty_scene::Scene;

#[test]
fn gpu_an_lod_a_proxy_volume_and_a_probe_reach_the_kept_rows() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = statics();
    let ids = scene.world.ids_with_mesh();
    scene.world.mesh_mut(ids[8]).unwrap().receive_gi = ReceiveGi::LightProbes;
    frame(&mut r, &scene);
    let kept = rows(&r, &scene);
    let visible = solids(&mut r, &scene, &eye()).visible;
    let group = scene.add_entity("Group".to_string());
    let level = |screen_height, renderers| LodLevel {
        screen_height,
        renderers,
    };
    let levels = vec![level(2.0, vec![ids[6]]), level(0.0, vec![])];
    scene
        .world
        .set_lod_group(group, Some(LodGroupComponent { levels, size: 1.0 }));
    frame(&mut r, &scene);
    assert_eq!(
        solids(&mut r, &scene, &eye()).visible,
        visible - 1,
        "hidden"
    );
    holds(&mut r, &scene, "an LOD group");

    scene.probes.add_probe(Vec3::new(0.0, 1.0, -4.0));
    let volume = LightProbeProxyVolumeComponent::default();
    scene
        .world
        .set_light_probe_proxy_volume(ids[8], Some(volume));
    frame(&mut r, &scene);
    let packed = |r: &mut Renderer, scene: &Scene| {
        let s = solids(r, scene, &eye());
        s.draws
            .instances
            .iter()
            .filter(|i| i.proxy_volume != 0)
            .count()
    };
    assert_eq!(packed(&mut r, &scene), 1, "the volume's own instance");
    holds(&mut r, &scene, "a proxy volume");

    let probed = |r: &mut Renderer, scene: &Scene| {
        let s = solids(r, scene, &eye());
        s.draws
            .instances
            .iter()
            .filter(|i| i.reflection_probe != 0)
            .count()
    };
    assert_eq!(probed(&mut r, &scene), 0);
    let at = scene
        .reflection_probes
        .add(Vec3::new(0.0, 0.0, -4.0), Vec3::splat(9.0));
    let cube = cube_file("kept_statics.ktx2", 4, 40);
    scene.reflection_probes.set_cubemap(at, cube);
    frame(&mut r, &scene);
    assert_eq!(probed(&mut r, &scene) as u32, visible - 1, "each re-picked");
    holds(&mut r, &scene, "a reflection probe");
    scene.reflection_probes = Default::default();
    frame(&mut r, &scene);
    assert_eq!(probed(&mut r, &scene), 0, "the probe is gone");
    assert_eq!(rows(&r, &scene), kept, "no input dropped a row");
}
