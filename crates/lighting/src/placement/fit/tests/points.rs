use super::super::points::MOST;
use super::*;

fn inside(at: Vec3) -> bool {
    (at.abs() - HALF).max_element() <= 0.0
}

#[test]
fn a_closed_room_is_judged_on_its_inside_alone() {
    let level = one_room();
    assert!(level.points.iter().all(|p| inside(p.at)));
    let on = level.points.iter().filter(|p| p.normal.is_some()).count();
    assert!(on > 50 && on < level.points.len(), "{on}");
    let eyes = (level.points.iter()).filter(|p| (p.at.y - (0.05 + 1.6 - HALF.y)).abs() < 1e-3);
    assert!(eyes.count() > 5, "an actor's eyes");
}

#[test]
fn what_a_crate_covers_is_not_open() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    // Sunk into the floor, whose top is then met from inside it.
    let (lo, hi) = (Vec3::new(-2.0, -2.2, -2.0), Vec3::new(2.0, 0.0, 2.0));
    block(&mut scene, "Crate", lo, hi);
    let level = FitScene::of(&scene);
    let buried = |at: Vec3| at.cmpgt(lo).all() && at.cmplt(hi).all();
    assert!(!level.points.iter().any(|p| buried(p.at)));
    let top = |at: Vec3| (at.y - 0.05).abs() < 1e-3 && at.x.abs() < 2.0 && at.z.abs() < 2.0;
    assert!(level.points.iter().any(|p| top(p.at)), "its top is");
}

#[test]
fn a_room_over_a_plain_is_judged_inside_and_so_is_the_plain() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    let plain = Vec3::new(20.0, 0.5, 20.0);
    block(
        &mut scene,
        "Plain",
        -plain - Vec3::Y * 3.0,
        plain - Vec3::Y * 3.0,
    );
    let level = FitScene::of(&scene);
    let within = level.points.iter().filter(|p| inside(p.at)).count();
    assert!(within > 0 && within < level.points.len());
}

#[test]
fn a_floors_sliver_past_its_wall_opens_no_outside() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    for y in [-2.2, 2.2] {
        let half = Vec3::new(HALF.x + 1.0, 0.2, HALF.z + 1.0);
        block(&mut scene, "Slab", Vec3::Y * y - half, Vec3::Y * y + half);
    }
    let level = FitScene::of(&scene);
    assert!(!level.points.is_empty() && level.points.iter().all(|p| inside(p.at)));
}

#[test]
fn an_empty_level_has_no_points_and_a_vast_one_a_bounded_number() {
    let empty = FitScene::of(&Scene::new());
    let none = fit(&empty, vec![exact()]);
    assert_eq!((none.reach.points, none.reach.unreached), (0, None));
    let mut scene = Scene::new();
    let half = Vec3::new(100.0, 1.0, 100.0);
    block(&mut scene, "Plain", -half, half);
    let points = FitScene::of(&scene).points.len();
    assert!(points > MOST / 2 && points <= MOST * 3, "{points}");
}

#[test]
fn the_same_level_gives_the_same_numbers() {
    let probe = ReflectionProbe {
        rotation: yaw(10.0),
        ..exact()
    };
    let twice = [(); 2].map(|()| fit(&one_room(), vec![probe.clone()]));
    assert_eq!(twice[0], twice[1]);
}
