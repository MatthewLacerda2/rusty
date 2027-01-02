use glam::Vec3;

use super::tests::{holds, rows, solids, statics};
use crate::draw::batch::nearest_first::coarse_bucket;
use crate::draw::batch::sort::view_depth;
use crate::ibl::reflection_probes::gpu_tests::cube_file;
use crate::lod::{Groups, LodSelection, LEVEL_SHIFT};
use crate::scene::fixture::{eye, frame, RES};
use crate::{Frustum, InstanceData, Renderer};
use rusty_components::{LightProbeProxyVolumeComponent, LodGroupComponent, LodLevel, ReceiveGi};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};

/// The visible instances `of` says yes to.
fn count(r: &mut Renderer, scene: &Scene, of: fn(&InstanceData) -> bool) -> u32 {
    let drawn = solids(r, scene, &eye()).draws.instances;
    drawn.iter().filter(|i| of(i)).count() as u32
}

/// `renderer` alone in a group's first level, shown from `height` up.
fn group(scene: &mut Scene, renderer: u32, height: f32) {
    let group = scene.add_entity("Group".to_string());
    let level = |screen_height, renderers| LodLevel {
        screen_height,
        renderers,
        ..Default::default()
    };
    let levels = vec![level(height, vec![renderer]), level(0.0, vec![])];
    let lod = LodGroupComponent {
        levels,
        size: 1.0,
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(lod));
}

#[test]
fn gpu_an_lod_and_an_outline_reach_the_kept_rows_of_one_camera() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = statics();
    let ids = scene.world.ids_with_mesh();
    frame(&mut r, &scene);
    let (kept, all) = (rows(&r, &scene), count(&mut r, &scene, |_| true));
    group(&mut scene, ids[6], 2.0);
    group(&mut scene, ids[7], 0.0);
    frame(&mut r, &scene);
    assert_eq!(count(&mut r, &scene, |_| true), all - 1, "one is hidden");
    holds(&mut r, &scene, "an LOD group");
    scene.selected_entity_id = Some(ids[8]);
    let cam = eye();
    let frustum = Frustum::from_view_proj(cam.build_view_projection(1.0));
    let lod = LodSelection::for_view(&Groups::of(&scene), &cam, ViewMode::LOD_LEVEL, true);
    let (culled, marks) = (
        (&frustum, &lod, &mut Default::default()),
        (true, None, Default::default()),
    );
    let drawn = r.precreate_solid_resources(&scene, &cam, culled, marks);
    let levelled = |i: &&InstanceData| i.proxy_volume >> LEVEL_SHIFT != 0;
    assert_eq!(drawn.draws.instances.iter().filter(levelled).count(), 1);
    assert_eq!(drawn.draws.outline.len(), 1, "the selected prop's ring");
    assert_eq!(rows(&r, &scene), kept, "no row dropped");
}

#[test]
fn gpu_a_proxy_volume_draws_its_static_mesh_item_by_item() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = statics();
    let id = scene.world.ids_with_mesh()[8];
    scene.world.mesh_mut(id).unwrap().receive_gi = ReceiveGi::LightProbes;
    scene.probes.add_probe(Vec3::new(0.0, 1.0, -4.0));
    frame(&mut r, &scene);
    let kept = rows(&r, &scene);
    let volume = LightProbeProxyVolumeComponent::default();
    scene.world.set_light_probe_proxy_volume(id, Some(volume));
    frame(&mut r, &scene);
    assert_eq!(count(&mut r, &scene, |i| i.proxy_volume != 0), 1);
    assert_eq!(rows(&r, &scene), kept, "no row dropped");
    holds(&mut r, &scene, "a proxy volume");
}

#[test]
fn gpu_a_kept_row_picks_its_reflection_probe_again_when_the_probes_change() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let probed = |i: &InstanceData| i.reflection_probe != 0;
    let mut scene = statics();
    frame(&mut r, &scene);
    let kept = rows(&r, &scene);
    assert_eq!(count(&mut r, &scene, probed), 0);
    let probes = &mut scene.reflection_probes;
    let at = probes.add(Vec3::new(0.0, 0.0, -4.0), Vec3::splat(9.0));
    probes.set_cubemap(at, cube_file("kept_statics.ktx2", 4, 40));
    frame(&mut r, &scene);
    let all = count(&mut r, &scene, |_| true);
    assert_eq!(count(&mut r, &scene, probed), all);
    holds(&mut r, &scene, "a reflection probe");
    scene.reflection_probes = Default::default();
    frame(&mut r, &scene);
    assert_eq!(count(&mut r, &scene, probed), 0, "the probe is gone");
    assert_eq!(rows(&r, &scene), kept, "no row dropped");
}

/// Each opaque batch's instances as drawn, by object slot.
fn batches(r: &mut Renderer, scene: &Scene, cam: &Camera) -> Vec<Vec<u32>> {
    let draws = solids(r, scene, cam).draws;
    let of = |run: std::ops::Range<u32>| {
        let drawn = &draws.instances[run.start as usize..run.end as usize];
        drawn.iter().map(|i| i.object).collect()
    };
    draws
        .opaque
        .iter()
        .map(|b| of(b.instances.clone()))
        .collect()
}

#[test]
fn gpu_opposed_cameras_each_draw_a_batchs_kept_rows_nearest_bucket_first() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = statics();
    frame(&mut r, &scene);
    let along = |x, yaw| Camera::new(Vec3::new(x, 0.0, -4.0), yaw, 0.0);
    let mut drawn = Vec::new();
    for cam in [along(-1.5, 0.0), along(5.0, 180.0)] {
        let mut batches = batches(&mut r, &scene, &cam);
        let rs = r.retained.scene(scene.id()).unwrap();
        let bucket = |slot: &u32| {
            let (_, o) = rs.objects().find(|(_, o)| o.slot == *slot).unwrap();
            assert!(rs.statics.row(*slot).is_some(), "drawn from its row");
            coarse_bucket(view_depth(o.centre(o.bounds), cam.position, cam.forward()))
        };
        for batch in &mut batches {
            let buckets: Vec<u8> = batch.iter().map(bucket).collect();
            assert!(buckets.is_sorted(), "{:?}: {buckets:?}", cam.position);
            assert!(buckets[0] + 3 < buckets[buckets.len() - 1], "{buckets:?}");
            batch.sort_unstable();
        }
        batches.sort_unstable();
        drawn.push(batches);
    }
    assert_eq!(drawn[0], drawn[1], "both draw every prop");
}
