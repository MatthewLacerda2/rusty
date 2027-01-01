use super::*;

#[test]
fn gpu_plants_of_one_mesh_are_hit_as_one_shape_in_their_leaves_colour() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, ids) = wood(3);
    let red = MaterialAsset {
        base_color: [0.5, 0.0, 0.0],
        ..leaf()
    };
    scene.materials.insert("red".into(), red);
    scene
        .world
        .set_material(ids[2], Some(MaterialComponent::new("red")));
    for x in [0.0, 10.0, 20.0] {
        let found = top(&mut r, &scene, x);
        assert!(about(found, 0.85), "{found:?} at {x}");
    }
    let tree = &r.retained.scene(scene.id()).unwrap().rays;
    assert_eq!(tree.mesh_count(), 1, "whatever they wear");
    assert_eq!(color(&r, &scene, ids[0]), Some([0.1, 0.4, 0.05]));
    assert_eq!(color(&r, &scene, ids[2]), Some([0.5, 0.0, 0.0]));
    scene.world.set_static(ids[1], false);
    assert!(about(top(&mut r, &scene, 10.0), 0.85), "a mover's");
}

#[test]
fn gpu_an_edited_material_recolours_makes_or_unmakes_a_plant() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, ids) = wood(1);
    assert!(top(&mut r, &scene, 0.0).is_some());
    let edit = |scene: &mut Scene, edit: fn(&mut MaterialAsset)| {
        edit(scene.materials.get_mut("leaf").unwrap());
    };
    edit(&mut scene, |m| m.base_color = [0.5, 0.25, 0.0]);
    top(&mut r, &scene, 0.0);
    assert_eq!(color(&r, &scene, ids[0]), Some([0.5, 0.25, 0.0]));
    edit(&mut scene, |m| m.transmission = 0.0);
    assert_eq!(top(&mut r, &scene, 0.0), None, "a fence lets rays by");
    edit(&mut scene, |m| m.transmission = 0.2);
    assert!(about(top(&mut r, &scene, 0.0), 0.85));
    edit(&mut scene, |m| m.render_mode = RenderMode::Opaque);
    assert!(about(top(&mut r, &scene, 0.0), 1.0), "the mesh itself");
    let map = rusty_test_support::temp::dir().join("leaf.png");
    let paint = |rgb| image::RgbImage::from_pixel(2, 2, image::Rgb(rgb)).save(&map);
    paint([255, 0, 0]).unwrap();
    let path = map.to_string_lossy().into_owned();
    *scene.materials.get_mut("leaf").unwrap() = MaterialAsset {
        base_color: [1.0; 3],
        base_color_map: Some(path.as_str().into()),
        ..leaf()
    };
    top(&mut r, &scene, 0.0);
    assert_eq!(color(&r, &scene, ids[0]), Some([1.0, 0.0, 0.0]));
    paint([0, 0, 255]).unwrap();
    r.invalidate_textures(&[path]);
    top(&mut r, &scene, 0.0);
    assert_eq!(
        color(&r, &scene, ids[0]),
        Some([0.0, 0.0, 1.0]),
        "repainted"
    );
}

#[test]
fn gpu_an_edited_mesh_takes_a_new_shape_and_another_scene_its_own() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut scene, ids) = wood(2);
    assert!(about(top(&mut r, &scene, 0.0), 0.85));
    scene.define_mesh("crown", slab(4.0)).unwrap();
    assert!(about(top(&mut r, &scene, 10.0), 1.7), "redefined");
    let (mut other, _) = wood(1);
    other.define_mesh("crown", slab(6.0)).unwrap();
    assert!(about(top(&mut r, &other, 0.0), 2.55), "of the same name");
    assert!(about(top(&mut r, &scene, 0.0), 1.7));
    for &id in &ids {
        scene.world.set_mesh(id, None);
    }
    assert_eq!(top(&mut r, &scene, 0.0), None);
    let plants = &r.retained.scene(scene.id()).unwrap().ray_meshes.plants;
    assert!(plants.shapes.is_empty() && plants.looks.is_empty());
}
