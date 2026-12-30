use super::*;

#[test]
fn a_box_past_a_wall_counts_the_metres_past_its_near_side() {
    let mut p = exact();
    p.box_max.x += 3.0;
    let past = fit(&one_room(), vec![p]).through_walls.expect("a box");
    assert!((past.worst - 3.0).abs() < 0.01, "{past:?}");
    assert!(past.median < 0.01, "the other faces are on their walls");
}

#[test]
fn a_turned_box_is_followed_round() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    for id in scene.world.ids().to_vec() {
        if let Some(mut t) = scene.world.transform_mut(id) {
            (t.position, t.rotation) = (yaw(30.0) * t.position, yaw(30.0));
        }
    }
    let level = FitScene::of(&scene);
    let turned = ReflectionProbe {
        rotation: yaw(30.0),
        ..exact()
    };
    let on = fit(&level, vec![turned]);
    assert!(on.through_walls.expect("a box").worst < 0.01, "{on:?}");
    assert!(on.error.expect("points").worst < 0.02, "{on:?}");
    let off = fit(&level, vec![exact()]).through_walls.expect("a box");
    assert!(off.worst > 0.5, "{off:?}");
}

#[test]
fn a_crate_is_no_wall_and_a_wall_with_a_doorway_is() {
    let with = |lo: Vec3, hi: Vec3| {
        let mut scene = Scene::new();
        room(&mut scene, Vec3::ZERO);
        block(&mut scene, "Block", lo, hi);
        let level = FitScene::of(&scene);
        let probe = ReflectionProbe {
            position: Vec3::new(-3.0, 1.0, 2.0),
            ..exact()
        };
        fit(&level, vec![probe]).through_walls.expect("a box")
    };
    let crate_ = with(Vec3::new(1.0, -2.0, 1.0), Vec3::new(3.0, 0.0, 3.0));
    assert!(crate_.worst < 0.01, "{crate_:?}");
    let wall = with(Vec3::new(1.0, -2.0, -2.0), Vec3::new(1.5, 2.0, 4.0));
    assert!((wall.worst - 4.0).abs() < 0.01, "{wall:?}");
}

#[test]
fn a_box_with_no_inside_or_no_numbers_crosses_nothing() {
    let level = one_room();
    let flat = ReflectionProbe::new(Vec3::ZERO, Vec3::new(5.0, 0.0, 4.0));
    let broken = ReflectionProbe {
        box_max: Vec3::new(f32::NAN, 2.0, 4.0),
        ..exact()
    };
    for p in [flat, broken] {
        assert_eq!(fit(&level, vec![p]).through_walls, None);
    }
}
