use super::*;

/// Boxes with a mix of locks falling on a frozen one, a lock flipped on the way.
fn drop_boxes() -> Vec<[u32; 7]> {
    let mut scene = Scene::new();
    add_floor(&mut scene);
    add_body(
        &mut scene,
        Vec3::Y * 2.0,
        Vec3::new(2.0, 0.5, 2.0),
        (ALL, NONE),
    );
    let ids: Vec<u32> = (0..12)
        .map(|i| {
            let axis = |bit: u32| BVec3::new(i & bit > 0, i & (bit << 1) > 0, false);
            let at = Vec3::new(0.13 * (i % 4) as f32, 4.0 + 1.1 * i as f32, 0.07 * i as f32);
            add_body(&mut scene, at, Vec3::ONE, (axis(4), axis(1)))
        })
        .collect();
    let mut physics = PhysicsWorld::from_scene(&scene);
    for tick in 0..240 {
        if tick == 60 {
            scene.world.rigidbody_mut(ids[3]).unwrap().freeze_position = ALL;
        }
        run(&mut physics, &mut scene, 1);
    }
    let bits = |&id: &u32| {
        let t = scene.world.transform(id).unwrap();
        let (p, r) = (t.position, t.rotation);
        [p.x, p.y, p.z, r.x, r.y, r.z, r.w].map(f32::to_bits)
    };
    ids.iter().map(bits).collect()
}

#[test]
fn frozen_bodies_replay_bit_for_bit() {
    assert_eq!(drop_boxes(), drop_boxes());
}
