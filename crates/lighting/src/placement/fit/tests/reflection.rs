use super::*;
use crate::placement::fit::reflection::WORST_ERROR;

#[test]
fn a_box_that_is_its_room_scores_zero() {
    let fit = fit(&one_room(), vec![exact()]);
    assert_eq!(fit.reach.unreached, Some(0.0), "{fit:?}");
    let error = fit.error.expect("points");
    assert!(error.worst < 0.01, "{error:?}");
    assert!(fit.through_walls.expect("a box").worst < 0.01, "{fit:?}");
}

#[test]
fn the_same_box_moved_turned_or_grown_scores_worse() {
    let level = one_room();
    let moved = |by: Vec3| {
        let mut p = exact();
        (p.box_min, p.box_max) = (p.box_min + by, p.box_max + by);
        p
    };
    let turned = |degrees| ReflectionProbe {
        rotation: yaw(degrees),
        ..exact()
    };
    let grown = |by: f32| ReflectionProbe::new(Vec3::ZERO, HALF + by);
    // Most rays still land right off a box wrong on one side: its median stays at zero.
    let tail = |p: ReflectionProbe| fit(&level, vec![p]).error.expect("points").p95;
    for (what, a_little, a_lot) in [
        (
            "moved",
            moved(Vec3::X * 0.5),
            moved(Vec3::new(2.0, 0.0, 1.0)),
        ),
        ("turned", turned(10.0), turned(30.0)),
        ("grown", grown(0.5), grown(3.0)),
    ] {
        let (a_little, a_lot) = (tail(a_little), tail(a_lot));
        assert!(a_little > 0.1, "{what} a little: {a_little}");
        assert!(a_lot > a_little, "{what}: {a_little}, then {a_lot}");
    }
}

#[test]
fn a_room_with_no_probe_is_unreached() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    room(&mut scene, Vec3::X * 40.0);
    let level = FitScene::of(&scene);
    let one = fit(&level, vec![exact()]);
    let share = one.reach.unreached.expect("points");
    assert!((share - 0.5).abs() < 0.03, "half the points: {share}");
    assert!(
        one.error.expect("the other half").worst < 0.02,
        "over the reached alone"
    );
    let none = fit(&level, Vec::new());
    assert_eq!(none.reach.unreached, Some(1.0));
    assert_eq!((none.error, none.through_walls), (None, None));
}

#[test]
fn an_unprojected_probe_is_off_by_the_way_to_its_capture_point() {
    let far = ReflectionProbe {
        box_projection: false,
        ..exact()
    };
    let level = one_room();
    let near_fit = fit(&level, vec![far.clone()]);
    let error = near_fit.error.expect("points");
    assert!(error.median > 1.0 && error.worst <= WORST_ERROR);
    assert_eq!(near_fit.through_walls, None, "its box projects nothing");
}

#[test]
fn the_fallback_is_judged_unprojected_as_it_is_drawn() {
    let level = one_room();
    let fallback = ReflectionProbe {
        fallback: true,
        ..exact()
    };
    let unprojected = ReflectionProbe {
        box_projection: false,
        ..exact()
    };
    let drawn = fit(&level, vec![fallback]);
    assert_eq!(drawn, fit(&level, vec![unprojected]));
    assert!(drawn.error.expect("points").median > 1.0, "{drawn:?}");
    assert_eq!(drawn.through_walls, None);
}

#[test]
fn two_blended_probes_are_judged_by_what_each_adds() {
    let level = one_room();
    let bad = ReflectionProbe::new(Vec3::ZERO, HALF + 3.0);
    let median = |probes| fit(&level, probes).error.expect("points").median;
    let (good, both, worse) = (
        median(vec![exact()]),
        median(vec![exact(), bad.clone()]),
        median(vec![bad]),
    );
    assert!(good < both && both < worse, "{good} {both} {worse}");
}

#[test]
fn the_sky_seen_as_the_sky_is_no_error() {
    let mut scene = Scene::new();
    block(
        &mut scene,
        "Ground",
        Vec3::new(-10.0, -0.5, -10.0),
        Vec3::new(10.0, 0.0, 10.0),
    );
    let level = FitScene::of(&scene);
    let mut open = ReflectionProbe::new(Vec3::Y * 1.6, Vec3::splat(20.0));
    open.box_projection = false;
    let surfaces = fit(&level, vec![open]).error.expect("points");
    assert_eq!(surfaces.median, 0.0, "most rays go up: {surfaces:?}");
}

#[test]
fn a_box_short_of_its_room_leaves_the_rest_unreached() {
    let level = one_room();
    let mut low = exact();
    low.box_max.y = -HALF.y + 0.3;
    let reach = fit(&level, vec![low]).reach;
    let (surfaces, air) = (reach.unreached_surfaces, reach.unreached_air);
    assert!(air > Some(0.9), "eyes are over it: {reach:?}");
    assert!(surfaces > Some(0.5) && surfaces < Some(0.9), "{reach:?}");
    let mut near = exact();
    near.box_max.x -= 0.5;
    let reach = fit(&level, vec![near]).reach;
    assert!(
        reach.unreached > Some(0.05),
        "its blend margin is no inside: {reach:?}"
    );
}
