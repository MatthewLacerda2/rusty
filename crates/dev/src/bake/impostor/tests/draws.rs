use super::*;

#[test]
fn gpu_a_thousand_far_trees_are_one_draw_a_material() {
    let named = Named::new("wood");
    let mut scene = dark();
    let root = tree(&mut scene);
    let Some((mut host, first)) = baked(&mut scene, root, &named) else {
        return;
    };
    let mesh = scene.world.mesh(first).unwrap().clone();
    let worn = scene.world.material(first).unwrap().clone();
    scene.destroy_entity(root);
    for i in 0..1000 {
        let id = scene.add_entity("Far".into());
        scene.world.set_mesh(id, Some(mesh.clone()));
        scene.world.set_material(id, Some(worn.clone()));
        let mut t = scene.world.transform_mut(id).unwrap();
        t.position = Vec3::new((i % 40) as f32 * 2.0 - 40.0, 0.0, (i / 40) as f32 * -2.0);
        t.rotation = Quat::from_rotation_y(i as f32);
    }
    let camera = Camera::new(Vec3::new(0.0, 30.0, 120.0), -90.0, -15.0);
    let frame = host.draw(&scene, &camera, RES, RES).unwrap().unwrap();
    let counters = frame.counters;
    assert_eq!(counters.visible_entities, 1000, "{counters:?}");
    assert_eq!(counters.draw_calls, 1, "{counters:?}");
}

#[test]
fn gpu_baking_twice_writes_the_same_bytes_and_one_level() {
    let named = Named::new("twice");
    let mut scene = dark();
    let root = tree(&mut scene);
    let Some((_, first)) = baked(&mut scene, root, &named) else {
        return;
    };
    let once = named.bytes();
    let (_, second) = baked(&mut scene, root, &named).unwrap();
    assert!(once == named.bytes());
    assert!(!scene.world.contains(first), "the earlier picture is gone");
    let group = scene.world.lod_group(root).unwrap();
    let levels: Vec<_> = group.levels.iter().map(|l| l.renderers.len()).collect();
    assert_eq!(levels, [2, 1]);
    assert_eq!(group.levels[1].renderers, [second]);
    let heights = [0, 1].map(|l| group.levels[l].screen_height);
    assert_eq!(heights, [DEFAULT_HEIGHT, 0.0]);
}
