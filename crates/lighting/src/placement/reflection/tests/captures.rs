use super::*;
use crate::placement::reflection::capture::{point, CLEAR};
use crate::placement::reflection::walls::around;
use crate::placement::test_sites::pool;

#[test]
fn a_probe_looks_from_an_actors_eyes_clear_of_every_surface() {
    for (name, scene) in six_levels::six() {
        let placed = place(&scene);
        let level = Level::of(&scene, (placed.spaces(), &placed.layout.rays), None);
        for p in placed.fitted() {
            let space = placed.spaces().at(p.position);
            assert!(space.is_some(), "{name}: inside a solid: {p:?}");
            let clear = level.clear(p.position);
            assert!(clear >= CLEAR, "{name}: {clear} m from a surface: {p:?}");
        }
    }
    let shooter = place(&six_levels::shooter());
    assert!(shooter.fitted().all(|p| p.position.y == EYE_HEIGHT));
}

#[test]
fn a_block_in_the_middle_moves_the_point_beside_it() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (10.0, 10.0));
    block(
        &mut scene,
        Vec3::new(4.0, 0.0, 4.0),
        Vec3::new(6.0, 2.5, 6.0),
    );
    let placed = place(&scene);
    for p in placed.fitted() {
        let off = (p.position - Vec3::new(5.0, 0.0, 5.0)).abs();
        assert!(off.x.max(off.z) >= 1.0 + CLEAR, "in or at the block: {p:?}");
        let within = p.position.cmpgt(p.box_min) & p.position.cmplt(p.box_max);
        assert!(within.all(), "{p:?}");
    }
}

#[test]
fn a_lamp_hanging_over_the_middle_keeps_the_point_its_distance() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (10.0, 10.0));
    block(
        &mut scene,
        Vec3::new(4.9, 1.9, 4.9),
        Vec3::new(5.1, 4.0, 5.1),
    );
    let placed = place_on(&scene, 0.25);
    let p = placed.fitted().next().expect("the room's");
    let level = Level::of(&scene, (placed.spaces(), &placed.layout.rays), None);
    assert!(level.clear(p.position) >= CLEAR, "{p:?}");
}

#[test]
fn a_point_moves_from_behind_a_screen_to_where_the_walls_are_seen() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (12.0, 12.0));
    block(
        &mut scene,
        Vec3::new(6.7, 0.0, 5.2),
        Vec3::new(6.9, 3.2, 6.8),
    );
    let placed = place(&scene);
    let level = Level::of(&scene, (placed.spaces(), &placed.layout.rays), None);
    let space = placed
        .spaces()
        .at(Vec3::new(5.0, 1.5, 6.0))
        .expect("the room");
    let far = placed.spaces().at(Vec3::new(10.0, 1.5, 6.0));
    assert_eq!(far, Some(space), "the screen parts no room");
    let mut walls = around(&level, space, level.samples(space), Quat::IDENTITY);
    walls.met = (0..40)
        .map(|k| Vec3::new(11.9, 1.0, 4.0 + 0.1 * k as f32))
        .collect();
    let at = point(&level, space, level.samples(space), &walls).expect("a dry room");
    let seen = walls.met.iter().filter(|&&w| level.sees(at, w)).count();
    assert!(seen > 30, "{seen} of 40 from {at}");
}

#[test]
fn a_place_too_narrow_to_be_clear_in_takes_its_clearest_point() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (4.0, 0.9));
    let placed = place_on(&scene, 0.1);
    let p = placed.fitted().next().expect("the slot's");
    assert!((p.position.z - 0.45).abs() < 0.1, "{p:?}");
}

#[test]
fn no_point_is_at_or_under_the_water() {
    let mut scene = pool();
    let roof = [Vec3::new(-15.0, 4.0, -15.0), Vec3::new(15.0, 4.3, 15.0)];
    block(&mut scene, roof[0], roof[1]);
    for scene in [pool(), scene] {
        let plans = plan_static(&scene, &ReflectionPlacement::default());
        assert!(!plans.is_empty());
        let wet = |p: &Vec3| p.x.abs() < 3.0 && p.z.abs() < 3.0 && p.y <= 0.0;
        assert!(!plans.iter().any(|p| wet(&p.position)), "{plans:?}");
    }
}

#[test]
fn a_pool_on_the_roof_wets_no_room_under_it() {
    let mut scene = pool();
    let mut wall = |lo: [f32; 3], hi: [f32; 3]| block(&mut scene, Vec3::from(lo), Vec3::from(hi));
    wall([-3.0, -6.3, -3.0], [3.0, -6.0, 3.0]);
    for side in [-3.0, 2.7] {
        wall([side, -6.0, -3.0], [side + 0.3, -1.7, 3.0]);
        wall([-3.0, -6.0, side], [3.0, -1.7, side + 0.3]);
    }
    let placed = place(&scene);
    let under = placed.fitted().find(|p| p.position.y < -2.0);
    assert!(
        under.is_some(),
        "the room under the pool: {:?}",
        placed.plans
    );
}

#[test]
fn the_open_air_is_captured_outdoors_and_drawn_under_the_rooms() {
    let mut scene = crate::placement::test_sites::yard();
    crate::placement::test_sites::roofed_house(&mut scene);
    let plans = plan_static(&scene, &ReflectionPlacement::default());
    let open: Vec<_> = plans.iter().filter(|p| !p.box_projection).collect();
    assert_eq!(open.len(), 1, "{plans:?}");
    let at = open[0].position;
    assert!(
        at.x.abs() > 7.0 || at.z.abs() > 7.0 || at.y > 4.3,
        "indoors at {at}"
    );
    assert!(plans
        .iter()
        .all(|p| p.box_projection == (p.importance == 1)));
    assert_eq!(open[0].importance, OPEN_AIR_IMPORTANCE);
    assert!(open[0].probe().contains(Vec3::new(14.0, 1.0, 14.0)));
}
