//! `LightmapDensity` on a lit wall, read at the centre pixel.

use glam::Vec3;

use super::gpu_fixture::{near, shot, wall, RES};

use rusty_scene::Scene;

/// The wall, made static so a bake takes it, at `scale`.
fn static_wall(scale: Vec3) -> (Scene, u32) {
    let (mut scene, cam) = wall();
    let id = scene.find_entity_by_name("Wall").unwrap();
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).unwrap().scale = scale;
    (scene, cam)
}

/// Green dominant, whichever checker cell the pixel holds.
fn is_green(c: [u8; 3]) -> bool {
    c[1] > c[0] + 40 && c[1] > c[2] + 40
}

fn is_red(c: [u8; 3]) -> bool {
    c[0] > c[1] + 40 && c[0] > c[2] + 40
}

fn is_blue(c: [u8; 3]) -> bool {
    c[2] > c[0] + 40 && c[2] > c[1] + 40
}

#[test]
fn gpu_lightmap_density_shows_a_checker_for_a_mesh_never_baked() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let c = shot(&mut r, &mut scene, Some(cam), "LightmapDensity");
    assert!(is_green(c), "a normal-size density is green, got {c:?}");
}

#[test]
fn gpu_lightmap_density_is_flat_grey_for_a_mesh_no_bake_would_light() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    near(
        shot(&mut r, &mut scene, Some(cam), "LightmapDensity"),
        [128, 128, 128],
        "no lightmap is flat grey",
    );
    let (mut scene, cam) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let id = scene.find_entity_by_name("Wall").unwrap();
    scene.world.mesh_mut(id).unwrap().scale_in_lightmap = 0.0;
    near(
        shot(&mut r, &mut scene, Some(cam), "LightmapDensity"),
        [128, 128, 128],
        "scale_in_lightmap 0 is flat grey",
    );
}

#[test]
fn gpu_lightmap_density_is_red_where_the_packer_holds_the_edge_at_its_cap() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = static_wall(Vec3::new(4000.0, 4000.0, 0.2));
    let c = shot(&mut r, &mut scene, Some(cam), "LightmapDensity");
    assert!(is_red(c), "a density held at the cap is red, got {c:?}");
}

#[test]
fn gpu_lightmap_density_is_blue_where_the_bake_sizes_up_to_the_minimum() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = static_wall(Vec3::new(0.1, 0.1, 0.1));
    let c = shot(&mut r, &mut scene, Some(cam), "LightmapDensity");
    assert!(is_blue(c), "an edge at the minimum is blue, got {c:?}");
}

#[test]
fn gpu_lightmap_density_leaves_shaded_as_it_was() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let cam = Some(cam);
    let shaded = shot(&mut r, &mut scene, cam, "Shaded");
    shot(&mut r, &mut scene, cam, "LightmapDensity");
    near(
        shot(&mut r, &mut scene, cam, "Shaded"),
        shaded,
        "Shaded after LightmapDensity",
    );
}

#[test]
fn gpu_solid_object_packs_the_density_the_bake_would_size() {
    use crate::gpu::lightmaps::Lightmaps;
    use crate::test_gpu::headless_or_skip;
    use rusty_lighting::lightmap::BakeScene;

    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let maps = Lightmaps::new(&r.device, true);
    let (scene, _) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let id = scene.find_entity_by_name("Wall").unwrap();
    let object = crate::draw::uniforms::solid_object(
        &scene,
        id,
        (glam::Mat4::IDENTITY, Vec3::ZERO),
        &Default::default(),
        &maps,
        true,
    );
    let d = BakeScene::density(&scene, id, &scene.lighting_settings.lightmaps.sanitized());
    assert!(d.edge > 0, "a static wall is sized by the next bake");
    assert_eq!(
        object.in_bake >> 16,
        d.edge,
        "the edge rides in bits 16..31"
    );
    assert_eq!(
        object.in_bake & 1,
        0,
        "nothing is baked: the flag stays clear"
    );
}
