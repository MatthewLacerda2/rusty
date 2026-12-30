use super::*;
use crate::placement::reflection::split::{MOST_ERROR, MOST_PAST};

#[test]
fn a_straight_corridor_is_one_box_however_long() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (80.0, 4.0));
    let placed = place(&scene);
    assert_eq!(placed.fitted().count(), 1, "{:?}", placed.plans);
}

#[test]
fn a_curve_is_split_into_boxes_turned_along_it() {
    // Finer than coarse, the bend is one space.
    let placed = place_on(&six_levels::curve(), 0.25);
    let count = placed.fitted().count();
    assert!((4..=12).contains(&count), "{count} boxes");
    for p in placed.fitted() {
        let middle = p.probe().corners().iter().sum::<Vec3>() / 8.0;
        // Along the arc, a long side crosses the way to its centre.
        let size = p.box_max - p.box_min;
        let long = p.rotation * if size.x > size.z { Vec3::X } else { Vec3::Z };
        let across = long.dot(middle.normalize()).abs();
        assert!(size.x.max(size.z) < 5.0 || across < 0.35, "{across}: {p:?}");
    }
    let fit = FitScene::of(&six_levels::curve()).reflections(&placed.set());
    let median = fit.error.expect("points reached").median;
    assert!(median < MOST_ERROR, "{median}");
}

#[test]
fn no_box_of_the_six_levels_passes_a_wall_by_more_than_the_most() {
    for (name, scene) in six_levels::six() {
        let fit = FitScene::of(&scene).reflections(&place(&scene).set());
        let past = fit.through_walls.expect("a fitted box").worst;
        assert!(past <= MOST_PAST + 0.1, "{name}: {past}");
    }
}

#[test]
fn a_room_round_a_corner_is_split_and_one_with_a_pillar_is_not() {
    let mut bent = Scene::new();
    room(&mut bent, (0.0, 0.0), (24.0, 24.0));
    block(
        &mut bent,
        Vec3::new(5.0, 0.0, 5.0),
        Vec3::new(24.0, 4.0, 24.0),
    );
    let placed = place(&bent);
    let whole = |p: &ReflectionPlan| (p.box_max - p.box_min).min_element() > 20.0;
    assert!(placed.fitted().count() >= 2, "{:?}", placed.plans);
    assert!(!placed.fitted().any(whole), "{:?}", placed.plans);

    let mut pillared = Scene::new();
    room(&mut pillared, (0.0, 0.0), (12.0, 12.0));
    block(
        &mut pillared,
        Vec3::new(3.0, 0.0, 3.0),
        Vec3::new(3.6, 4.0, 3.6),
    );
    let placed = place(&pillared);
    assert_eq!(placed.fitted().count(), 1, "{:?}", placed.plans);
}

#[test]
fn a_box_just_past_the_most_is_split_where_its_halves_fit() {
    let step = MOST_PAST * 1.1;
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (32.0, 16.0));
    block(
        &mut scene,
        Vec3::new(16.0, 0.0, 16.0 - step),
        Vec3::new(32.0, 4.0, 16.0),
    );
    let placed = place_on(&scene, 0.25);
    let walled = placed.spaces().spaces.iter().filter(|s| !s.open);
    assert_eq!(walled.count(), 1, "one space");
    assert_eq!(placed.fitted().count(), 2, "{:?}", placed.plans);
}

#[test]
fn a_wall_moved_changes_only_the_probes_of_the_rooms_beside_it() {
    let level = |wall: f32| {
        let mut scene = Scene::new();
        room(&mut scene, (0.0, 0.0), (40.0, 8.0));
        for x in [10.0, 20.0 + wall, 30.0] {
            block(
                &mut scene,
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 0.3, 4.0, 8.0),
            );
        }
        place(&scene).plans
    };
    let (before, again, after) = (level(0.0), level(0.0), level(1.0));
    assert_eq!(before, again, "nothing changed");
    let moved = |a: &[ReflectionPlan], b: &[ReflectionPlan]| {
        let gone = a.iter().filter(|p| !b.contains(p));
        gone.map(|p| p.position.x).collect::<Vec<_>>()
    };
    for x in [moved(&before, &after), moved(&after, &before)] {
        assert_eq!(x.len(), 2, "{x:?}");
        assert!(x.iter().all(|x| (10.0..30.3).contains(x)), "{x:?}");
    }
}
