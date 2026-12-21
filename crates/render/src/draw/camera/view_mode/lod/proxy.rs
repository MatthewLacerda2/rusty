//! `LodLevel` against a proxy volume: the mesh keeps its volume, and `Shaded` comes back.

use glam::Vec3;

use super::super::gpu_fixture::{centre, near};
use super::tests::NO_GROUP;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// Probes whose light rises with height.
fn rising_probes() -> rusty_scene::lighting::probe::ProbeVolume {
    let mut probes = rusty_scene::lighting::probe::ProbeVolume::new();
    probes.fill_grid(Vec3::new(-2.0, 0.0, -5.0), Vec3::new(2.0, 4.0, 0.0), 1.0);
    for p in probes.probes_mut() {
        let y = p.position.y;
        p.sh.coeffs[0] = [y; 3];
        p.sh.coeffs[1] = [-y; 3];
        p.sh.coeffs[2] = [1.0; 3];
        p.sh.coeffs[4] = [9.0; 3];
    }
    probes
}

#[test]
fn gpu_lod_level_a_proxy_volume_mesh_reads_its_volume_and_shaded_comes_back() {
    use rusty_components::{LightProbeProxyVolumeComponent as Volume, ProxyResolutionMode};
    use rusty_scene::view_mode::ViewMode;

    let Some(mut r) = crate::test_gpu::headless_or_skip(
        super::super::gpu_fixture::RES,
        super::super::gpu_fixture::RES,
    ) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene.probes = rising_probes();
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(Default::default()));
    let id = create_entity(&mut scene, "Lit", Some(Primitive::Box));
    scene.world.transform_mut(id).unwrap().position = Vec3::new(0.0, 0.0, -3.0);
    let volume = Volume {
        resolution_mode: ProxyResolutionMode::Custom,
        grid_resolution: [1, 4, 1],
        ..Default::default()
    };
    let shaded = |r: &mut crate::Renderer, scene: &mut Scene, mode: &str| {
        scene
            .cameras
            .view_modes
            .set(Some(cam), ViewMode::parse(mode).unwrap());
        centre(r, scene)
    };
    scene.world.set_light_probe_proxy_volume(id, Some(volume));
    let with_volume = shaded(&mut r, &mut scene, "Shaded");
    let tinted = shaded(&mut r, &mut scene, "LodLevel");
    let back = shaded(&mut r, &mut scene, "Shaded");
    scene.world.set_light_probe_proxy_volume(id, None);
    let without = shaded(&mut r, &mut scene, "Shaded");
    assert_eq!(
        back, with_volume,
        "Shaded after a LodLevel frame reads the same volume"
    );
    assert_ne!(with_volume, without, "the volume changes the lit mesh");
    near(
        tinted,
        NO_GROUP,
        "a box in no LOD Group reads grey under LodLevel",
    );
}
