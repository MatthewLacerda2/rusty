//! `solid_object` packs a density only while a camera draws `LightmapDensity`.

use glam::Vec3;

use super::gpu_fixture::wall;

fn static_wall(scale: Vec3) -> (rusty_scene::Scene, u32) {
    let (mut scene, cam) = wall();
    let id = scene.find_entity_by_name("Wall").unwrap();
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).unwrap().scale = scale;
    (scene, cam)
}

#[test]
fn gpu_solid_object_packs_no_density_while_no_camera_draws_it() {
    use crate::gpu::lightmaps::Lightmaps;
    use crate::test_gpu::headless_or_skip;

    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let maps = Lightmaps::new(&r.device, true);
    let (mut scene, _) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let id = scene.find_entity_by_name("Wall").unwrap();
    let pack = |scene: &rusty_scene::Scene| {
        crate::draw::uniforms::solid_object(
            scene,
            id,
            (glam::Mat4::IDENTITY, Vec3::ZERO),
            &Default::default(),
            &maps,
            false,
        )
        .in_bake
    };
    assert_eq!(
        pack(&scene) >> 16,
        0,
        "a static wall in Shaded sizes no density"
    );
    scene.lighting_settings.lightmaps.texels_per_unit = 16.0;
    assert_eq!(
        pack(&scene) >> 16,
        0,
        "an edit to texelsPerUnit in Shaded still sizes none"
    );
}
