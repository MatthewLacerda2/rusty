use super::super::Nursery;
use super::*;
use crate::gpu::pipelines::plant_sway_tests::Sway;
use rusty_components::mesh::NO_RAY_MESH;
use rusty_components::{LodGroupComponent, LodLevel};

#[test]
fn gpu_a_named_ray_mesh_wins_none_keeps_a_plant_out_and_a_group_shows_its_finest() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, ids) = wood(2);
    let name = |scene: &mut Scene, id, name: Option<&str>| {
        scene.world.mesh_mut(id).unwrap().ray_mesh = name.map(str::to_string);
    };
    scene.define_mesh("tall", slab(5.0)).unwrap();
    for (named, want) in [("tall", Some(2.5)), (NO_RAY_MESH, None), ("absent", None)] {
        name(&mut scene, ids[0], Some(named));
        assert_eq!(top(&mut r, &scene, 0.0), want, "{named}");
        assert!(about(top(&mut r, &scene, 10.0), 0.85), "its neighbour");
    }
    name(&mut scene, ids[0], None);
    assert!(about(top(&mut r, &scene, 0.0), 0.85));
    let level = |id| LodLevel {
        renderers: vec![id],
        ..LodLevel::default()
    };
    let group = LodGroupComponent {
        levels: vec![level(ids[0]), level(ids[1])],
        ..Default::default()
    };
    scene.world.set_lod_group(ids[0], Some(group));
    assert!(about(top(&mut r, &scene, 0.0), 0.85));
    assert_eq!(top(&mut r, &scene, 10.0), None, "the coarser level");
    name(&mut scene, ids[1], Some(NO_RAY_MESH));
    assert_eq!(top(&mut r, &scene, 0.0), None, "one speaks for the group");
    name(&mut scene, ids[1], None);
    scene.world.set_lod_group(ids[0], None);
    assert!(about(top(&mut r, &scene, 10.0), 0.85), "no group");
}

#[test]
fn gpu_what_sways_is_a_plant_and_its_solid_leaves_are_the_crown() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let sway = Sway::bake("plants");
    let (mut scene, ids) = wood(1);
    let solid = MaterialAsset {
        base_color: [0.2; 3],
        shader: Some(sway.0.clone()),
        ..Default::default()
    };
    scene.materials.insert("leaf".into(), solid);
    assert!(about(top(&mut r, &scene, 0.0), 0.85));
    assert_eq!(color(&r, &scene, ids[0]), Some([0.2; 3]));
}

#[test]
fn gpu_a_window_s_frame_waits_for_no_shape() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    r.retained.nursery = Nursery::default();
    let (mut scene, _) = wood(1);
    assert_eq!(top(&mut r, &scene, 0.0), None, "asked for, not made");
    // What is under way is of the mesh as it was.
    scene.define_mesh("crown", slab(4.0)).unwrap();
    let found = (0..2000).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(5));
        top(&mut r, &scene, 0.0)
    });
    assert!(about(found, 1.7), "{found:?}");
}

#[test]
fn gpu_a_lightmapped_plant_s_shape_is_lit_by_the_probes_it_does_not_read() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, ids) = wood(1);
    let probe = scene.probes.add_probe(Vec3::ZERO);
    scene.probes.probes_mut()[probe].sh.coeffs[0] = [3.0, 0.0, 0.0];
    let lit = |r: &mut Renderer, scene: &Scene| {
        r.extract_scene(scene);
        let object = r.retained.scene(scene.id()).unwrap().object(ids[0]);
        let data = r.retained.objects.get(object.unwrap().slot);
        (data.use_sh, data.sh[0][0])
    };
    assert_eq!(lit(&mut r, &scene), (2, 3.0));
    scene.world.mesh_mut(ids[0]).unwrap().ray_mesh = Some(NO_RAY_MESH.into());
    assert_eq!(lit(&mut r, &scene).0, 0);
}
