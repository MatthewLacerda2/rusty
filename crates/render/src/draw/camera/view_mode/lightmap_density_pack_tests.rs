//! `solid_object`'s packed density, and what the checker reads of it, on a static wall.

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

fn pack(r: &crate::Renderer, scene: &rusty_scene::Scene, id: u32, density_view: bool) -> u32 {
    use crate::gpu::lightmaps::Lightmaps;
    let maps = Lightmaps::new(&r.device, true);
    let args = (glam::Mat4::IDENTITY, Vec3::ZERO);
    let object = crate::draw::uniforms::solid_object(
        scene,
        id,
        args,
        &Default::default(),
        &maps,
        density_view,
    );
    object.in_bake
}

#[test]
fn gpu_a_mesh_with_no_lightmap_uvs_packs_no_density() {
    let Some(r) = crate::test_gpu::headless_or_skip(4, 4) else {
        return;
    };
    let (mut scene, _) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let id = scene.find_entity_by_name("Wall").unwrap();
    assert!(
        pack(&r, &scene, id, true) >> 16 > 0,
        "the wall has UVs: sized"
    );
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    mesh.vertices_mut()
        .iter_mut()
        .for_each(|v| v.lightmap_uv = [0.0, 0.0]);
    drop(mesh);
    assert_eq!(pack(&r, &scene, id, true) >> 16, 0, "no UV area: edge 0");
}

/// The shader's `ssil_realtime` line reads `in_bake_flag` = bit 0 only.
#[test]
fn gpu_the_baked_flag_reads_the_same_with_an_edge_packed_above_it() {
    let Some(r) = crate::test_gpu::headless_or_skip(4, 4) else {
        return;
    };
    let (mut scene, _) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    let id = scene.find_entity_by_name("Wall").unwrap();
    let flag = |p: u32| p & 1 != 0;
    let unbaked = pack(&r, &scene, id, true);
    scene.lightmaps.took_in_baked(id);
    let baked = pack(&r, &scene, id, true);
    assert!(unbaked >> 16 > 0 && baked >> 16 > 0, "an edge is packed");
    assert!(!flag(unbaked), "an unbaked mesh reads unbaked");
    assert!(flag(baked), "a baked mesh reads baked");
    assert_eq!(baked >> 16, unbaked >> 16, "the edge does not depend on it");
}

#[test]
fn gpu_lightmap_density_checker_changes_one_texel_over_on_a_mesh_never_baked() {
    use super::gpu_fixture::{shot, RES};
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = static_wall(Vec3::new(8.0, 8.0, 0.2));
    scene.lighting_settings.lightmaps.texels_per_unit = 1.0;
    shot(&mut r, &mut scene, Some(cam), "LightmapDensity");
    let mut view = crate::RenderView::offscreen(&r.device, crate::OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let eye = rusty_scene::Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(&mut view, &scene, &eye, &out, false);
    let px = crate::readback::read_texture_rgba8(
        &r.device,
        &r.queue,
        view.color_target().unwrap(),
        RES,
        RES,
    );
    let row = (RES / 2 * RES * 4) as usize;
    let greens: std::collections::BTreeSet<u8> =
        (0..RES as usize).map(|x| px[row + x * 4 + 1]).collect();
    assert!(greens.len() >= 2, "a checker alternates: {greens:?}");
}
