use super::*;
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
    block(
        &mut scene,
        Vec3::new(30.0, -0.3, 0.0),
        Vec3::new(60.0, 0.0, 30.0),
    );
    room(&mut scene, (31.0, 1.0), (33.0, 3.0));
    room(&mut scene, (40.0, 5.0), (55.0, 20.0));
    let few = plan_with(&scene, 2, &[]);
    assert!(few.len() <= 2);
    let small = Vec3::new(32.0, 1.0, 2.0);
    assert!(!few.iter().any(|p| p.probe().contains(small)), "{few:?}");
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
fn a_manual_probe_over_a_turned_street_is_judged_by_the_turned_box() {
    let scene = six_levels::streets(std::f32::consts::PI / 6.0);
    let all = plan_with(&scene, 64, &[]);
    let mut manual = all[0].probe();
    manual.manual = true;
    let left = plan_with(&scene, 64, &[manual]);
    assert_eq!(left, all[1..], "only its own");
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
