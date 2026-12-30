use super::*;

#[test]
fn each_of_the_shooters_rooms_gets_one_box_on_its_walls() {
    let placed = place(&six_levels::shooter());
    assert_eq!(placed.fitted().count(), 4, "{:?}", placed.plans);
    for (lo, hi) in [
        ([0.0, 0.0, 0.0], [14.85, 4.0, 7.7]),
        ([15.15, 0.0, 0.0], [30.0, 4.0, 7.7]),
        ([0.0, 0.0, 8.0], [30.0, 4.0, 12.0]),
        ([0.0, 0.0, 12.3], [30.0, 4.0, 20.0]),
    ] {
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        let on = |p: &&ReflectionPlan| near(p.box_min, lo, 1e-3) && near(p.box_max, hi, 1e-3);
        let own = placed.fitted().find(on);
        let own = own.unwrap_or_else(|| panic!("none on {lo}..{hi}: {:?}", placed.plans));
        assert_eq!(
            own.rotation,
            Quat::IDENTITY,
            "a straight level turns nothing"
        );
    }
}

#[test]
fn every_space_of_the_six_levels_is_in_some_box() {
    for (name, scene) in six_levels::six() {
        let placed = place(&scene);
        for s in placed.spaces().spaces.iter().filter(|s| !s.open) {
            assert!(
                !placed.holding(s.widest).is_empty(),
                "{name}: none for {s:?}"
            );
        }
        let open = placed.plans.iter().filter(|p| !p.box_projection);
        assert_eq!(open.count(), 1, "{name}: the open air's");
    }
}

#[test]
fn a_box_ends_at_its_walls_behind_a_row_of_crates_and_on_a_coarse_grid() {
    let mut scene = Scene::new();
    room(&mut scene, (0.13, 0.21), (12.37, 9.46));
    for k in 0..4 {
        let x = 1.0 + 3.0 * k as f32;
        block(
            &mut scene,
            Vec3::new(x, 0.0, 8.0),
            Vec3::new(x + 1.2, 1.2, 9.2),
        );
    }
    let solids = boxes(&scene);
    for cell in [0.25, 0.9] {
        let layout = layout(&solids, cell);
        let plans = plan_reflection_probes(&scene, &layout, None, &Default::default(), &[]);
        let own = plans.iter().find(|p| p.box_projection).expect("the room's");
        let (lo, hi) = (Vec3::new(0.13, 0.0, 0.21), Vec3::new(12.37, 4.0, 9.46));
        assert!(near(own.box_min, lo, 1e-3), "{cell}: {own:?}");
        assert!(near(own.box_max, hi, 1e-3), "{cell}: {own:?}");
    }
}

#[test]
fn a_crate_standing_askew_turns_no_box() {
    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (10.0, 8.0));
    block(
        &mut scene,
        Vec3::new(4.0, 0.0, 3.0),
        Vec3::new(6.0, 2.0, 5.0),
    );
    let id = *scene.world.ids_with_collider().last().expect("the crate");
    let mut t = scene.world.transform_mut(id).expect("it stands somewhere");
    t.rotation = Quat::from_rotation_y(0.4);
    drop(t);
    let placed = place(&scene);
    assert!(placed.fitted().count() > 0);
    assert!(placed.fitted().all(|p| p.rotation == Quat::IDENTITY));
}

#[test]
fn a_blend_is_a_share_of_the_room_held_to_its_door() {
    let blend = |door: Option<f32>| {
        let mut scene = Scene::new();
        room(&mut scene, (0.0, 0.0), (20.3, 10.0));
        let half = door.unwrap_or(0.0) * 0.5;
        block(
            &mut scene,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.3, 4.0, 5.0 - half),
        );
        block(
            &mut scene,
            Vec3::new(10.0, 0.0, 5.0 + half),
            Vec3::new(10.3, 4.0, 10.0),
        );
        let placed = place_on(&scene, 0.25);
        let first = placed.fitted().next().expect("a room");
        first.blend_distance
    };
    assert!((blend(None) - 1.5).abs() < 0.01, "0.15 of 10 m");
    let door = blend(Some(1.0));
    assert!((0.35..=0.65).contains(&door), "half of a 1 m door: {door}");
}

#[test]
fn a_blend_is_held_to_a_door_onto_open_ground() {
    let mut scene = Scene::new();
    let mut wall = |lo: [f32; 3], hi: [f32; 3]| block(&mut scene, lo.into(), hi.into());
    wall([-20.0, -0.3, -20.0], [30.0, 0.0, 30.0]);
    wall([-0.3, 4.0, -0.3], [10.3, 4.3, 10.3]);
    wall([-0.3, 0.0, -0.3], [0.0, 4.0, 10.3]);
    wall([0.0, 0.0, -0.3], [10.0, 4.0, 0.0]);
    wall([0.0, 0.0, 10.0], [10.0, 4.0, 10.3]);
    wall([10.0, 0.0, -0.3], [10.3, 4.0, 4.5]);
    wall([10.0, 0.0, 5.5], [10.3, 4.0, 10.3]);
    let placed = place_on(&scene, 0.25);
    let held = placed.holding(Vec3::new(5.0, 1.5, 5.0));
    let blend = held.first().expect("the room's").blend_distance;
    assert!(
        (0.35..=0.65).contains(&blend),
        "half of a 1 m door: {blend}"
    );
}

#[test]
fn a_nook_in_a_room_gets_no_box_of_its_own_and_a_closet_does() {
    let placed = place_on(&six_levels::tiers(), 0.25);
    let small = |s: &&crate::placement::spaces::Space| !s.open && s.volume < NOOK;
    let nook = placed.spaces().spaces.iter().find(small);
    let nook = nook.expect("the ramp's foot").volume;
    assert!(placed.fitted().all(|p| p.volume() > nook * 2.0), "{nook}");

    let mut scene = Scene::new();
    room(&mut scene, (0.0, 0.0), (1.3, 1.3));
    room(&mut scene, (10.0, 0.0), (16.0, 6.0));
    let placed = place_on(&scene, 0.25);
    assert_eq!(placed.fitted().count(), 2, "{:?}", placed.plans);
}
