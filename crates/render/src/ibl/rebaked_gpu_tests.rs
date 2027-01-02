use rusty_ibl::ktx2_encode::flat_cube;

#[test]
fn gpu_a_cubemap_rebaked_at_a_cached_path_reloads() {
    use rusty_test_support::rebakes::{follows_rebakes, Bake};
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(4, 4) else {
        return;
    };
    let size = |bake| if bake == Bake::A { 4 } else { 8 };
    let path = rusty_test_support::temp::dir().join("probe.ktx2");
    follows_rebakes(
        &path.to_string_lossy(),
        |p, bake| {
            let bytes = flat_cube(size(bake), 1);
            rusty_core::fs::written::write(std::path::Path::new(p), &bytes).unwrap();
        },
        |p| {
            renderer.refresh_textures();
            let mut scene = rusty_scene::Scene::new();
            let i = (scene.reflection_probes).add(glam::Vec3::ZERO, glam::Vec3::ONE);
            scene.reflection_probes.set_cubemap(i, p.to_string());
            renderer.update_reflection_probes(&scene, glam::Vec3::ZERO);
            let probes = &renderer.reflection_probes;
            (probes.probe_for(glam::Vec3::ZERO) != 0).then(|| probes.face())
        },
        |loaded, bake| *loaded == Some(size(bake)),
    );
}

#[test]
fn gpu_rebaking_a_resident_cubemap_recopies_it() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(4, 4) else {
        return;
    };
    let path = rusty_test_support::temp::dir().join("bound.ktx2");
    let write = || {
        let bytes = flat_cube(4, 1);
        rusty_core::fs::written::write(&path, &bytes).unwrap();
    };
    write();
    let mut scene = rusty_scene::Scene::new();
    let i = scene
        .reflection_probes
        .add(glam::Vec3::ZERO, glam::Vec3::ONE);
    let key = path.to_string_lossy().into_owned();
    scene.reflection_probes.set_cubemap(i, key);
    renderer.update_reflection_probes(&scene, glam::Vec3::ZERO);
    renderer.update_reflection_probes(&scene, glam::Vec3::ZERO);
    assert_eq!(
        renderer.reflection_probes.copies, 1,
        "a resident cube stays"
    );
    renderer.global_bind_group_dirty = false;
    write();
    renderer.refresh_textures();
    renderer.update_reflection_probes(&scene, glam::Vec3::ZERO);
    assert_eq!(
        renderer.reflection_probes.copies, 2,
        "the re-bake is copied in"
    );
    assert!(!renderer.global_bind_group_dirty, "same size: same array");
}
