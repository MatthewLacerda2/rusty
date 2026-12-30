use super::*;
use crate::placement::reflection::split::MOST_PAST;
use crate::placement::test_level::grid_of_rooms;
use rusty_scene::ReflectionProbe;

fn plan_with(scene: &Scene, max_probes: usize, manual: &[ReflectionProbe]) -> Vec<ReflectionPlan> {
    plan_on(scene, COARSE, (max_probes, manual))
}

fn plan_on(
    scene: &Scene,
    cell: f32,
    (max_probes, manual): (usize, &[ReflectionProbe]),
) -> Vec<ReflectionPlan> {
    let params = ReflectionPlacement {
        max_probes,
        ..ReflectionPlacement::default()
    };
    let solids = crate::placement::spaces::tests::solids(scene);
    let plans = plan_reflection_probes(scene, &layout(&solids, cell), None, &params, manual);
    plans.into_iter().filter(|p| p.box_projection).collect()
}

#[test]
fn a_grid_of_rooms_gets_a_probe_a_room() {
    let scene = grid_of_rooms(4, 20.0);
    let plans = plan_with(&scene, 512, &[]);
    assert_eq!(plans.len(), 16);
    assert_eq!(plans, plan_with(&scene, 512, &[]), "the same twice");
}

#[test]
fn past_the_ceiling_split_spaces_join_first_then_the_smallest_go() {
    let mut scene = six_levels::curve();
    let all = plan_on(&scene, 0.25, (64, &[]));
    assert!(all.len() > 2);
    let joined = plan_on(&scene, 0.25, (all.len() - 1, &[]));
    assert_eq!(joined.len(), 1, "the curve in one box");
    let set = ReflectionProbeSet {
        probes: joined.iter().map(ReflectionPlan::probe).collect(),
        ..ReflectionProbeSet::default()
    };
    let past = FitScene::of(&scene).reflections(&set).through_walls;
    let past = past.expect("a fitted box").worst;
    assert!(
        past <= MOST_PAST + 0.1,
        "{past}: pulled in as its parts are"
    );
    let size = joined[0].box_max - joined[0].box_min;
    assert!(joined[0].blend_distance <= size.x.min(size.z) * 0.15 + 1e-3);
    block(
        &mut scene,
        Vec3::new(30.0, -0.3, 0.0),
        Vec3::new(60.0, 0.0, 30.0),
    );
    room(&mut scene, (31.0, 1.0), (33.0, 3.0));
    room(&mut scene, (40.0, 5.0), (55.0, 20.0));
    let few = plan_with(&scene, 2, &[]);
    assert!(few.len() <= 2);
    let large = Vec3::new(47.0, 1.0, 12.0);
    assert!(few.iter().any(|p| p.probe().contains(large)), "{few:?}");
}

#[test]
fn a_manual_probe_keeps_the_room_it_covers_and_no_other() {
    let mut scene = Scene::new();
    room(&mut scene, (-5.0, -5.0), (5.0, 5.0));
    let small = ReflectionProbe::new(Vec3::new(0.0, 1.6, 0.0), Vec3::ONE);
    assert_eq!(
        plan_with(&scene, 64, &[small]).len(),
        1,
        "a corner is not the room"
    );
    let whole = ReflectionProbe::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(5.0, 2.0, 5.0));
    assert_eq!(plan_with(&scene, 64, std::slice::from_ref(&whole)).len(), 0);
    assert_eq!(
        plan_with(&scene, 1, &[whole]).len(),
        0,
        "it fills the ceiling"
    );
}

#[test]
fn the_open_airs_probe_made_manual_or_the_fallback_takes_no_room() {
    let mut scene = Scene::new();
    let ground = (Vec3::new(-20.0, -0.6, -20.0), Vec3::new(30.0, -0.3, 30.0));
    block(&mut scene, ground.0, ground.1);
    room(&mut scene, (0.0, 0.0), (8.0, 8.0));
    let layout = layout(&crate::placement::spaces::tests::solids(&scene), COARSE);
    let plan = |manual: &[ReflectionProbe]| {
        plan_reflection_probes(&scene, &layout, None, &Default::default(), manual)
    };
    let all = plan(&[]);
    let (rooms, open): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| p.box_projection);
    let [open] = open[..] else {
        panic!("one for the open air: {open:?}")
    };
    assert!(!rooms.is_empty() && rooms.iter().all(|p| p.covered(&open.probe()) > 0.5));
    for (box_projection, fallback) in [(false, false), (false, true), (true, true)] {
        let mut manual = open.probe();
        (manual.box_projection, manual.fallback) = (box_projection, fallback);
        assert_eq!(plan(&[manual]), rooms, "all but the open air's");
    }
}

#[test]
fn how_much_a_manual_probe_covers_is_judged_by_the_turned_box() {
    let along = ReflectionPlan {
        position: Vec3::new(3.0, 1.0, 2.0),
        box_min: Vec3::new(-7.0, 0.0, 1.0),
        box_max: Vec3::new(13.0, 3.0, 3.0),
        rotation: Quat::from_rotation_y(0.7),
        box_projection: true,
        blend_distance: 1.0,
        importance: 1,
    };
    let across = ReflectionPlan {
        rotation: Quat::from_rotation_y(0.7 + std::f32::consts::FRAC_PI_2),
        ..along
    };
    assert!(along.covered(&along.probe()) > 0.99);
    assert!(along.covered(&across.probe()) < 0.3);
}

#[test]
fn a_loaded_neighbours_spaces_are_not_planned() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (6.0, 6.0));
    room(&mut scene, (20.0, 0.0), (26.0, 6.0));
    let layout = layout(&crate::placement::spaces::tests::solids(&scene), COARSE);
    let spaces = layout.spaces.as_ref().expect("two rooms");
    let mut level = Level::of(&scene, (spaces, &layout.rays), None);
    level.own = Some((Vec3::splat(-0.3), Vec3::new(6.3, 4.3, 6.3)));
    let ours = |x: f32| level.ours(spaces.at(Vec3::new(x, 1.5, 3.0)).expect("a room"));
    assert!(ours(3.0) && !ours(23.0));
}

#[test]
fn nothing_solid_or_a_sound_corner_short_places_nothing_and_breaks_nothing() {
    let plan = |solids: &[Solid]| {
        let layout = Layout::of(solids);
        plan_reflection_probes(&Scene::new(), &layout, None, &Default::default(), &[])
    };
    assert!(plan(&[]).is_empty());
    let mut torn = Solid::cuboid(Vec3::ZERO, Vec3::new(8.0, 0.3, 8.0));
    torn.triangles.push([0, 1, 99]);
    torn.vertices.push(Vec3::NAN);
    torn.triangles.push([0, 1, 8]);
    assert!(plan(&[torn]).iter().all(|p| p.position.is_finite()));
}
