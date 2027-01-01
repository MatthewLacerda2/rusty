use super::*;

const TWO: &[(f32, f32)] = &[(10.0, 2.0), (10.0, 8.0)];
const FROM: Vec3 = Vec3::new(3.0, 1.0, 2.5);
const TO: Vec3 = Vec3::new(17.0, 1.0, 2.5);

fn at(z: f32) -> Vec3 {
    Vec3::new(10.0, 1.0, z)
}

/// The z of the doorway the route takes.
fn through(net: &Net) -> Option<f32> {
    way(net, FROM, TO, &walled(TWO)).map(|r| r.points()[0].z)
}

#[test]
fn a_shut_door_sends_the_route_round_it_and_an_open_one_lets_it_back() {
    let level = rooms(0.0, &[&[2.0, 8.0]]);
    let mut net = net(&[&level]);
    door(&mut net, 1, true, at(2.0));
    assert_eq!(through(&net), Some(2.0));
    door(&mut net, 1, false, at(2.0));
    assert_eq!(through(&net), Some(8.0));
    door(&mut net, 2, false, at(8.0));
    assert_eq!(through(&net), None, "both shut");
    door(&mut net, 1, true, at(2.0));
    assert_eq!(through(&net), Some(2.0));
}

#[test]
fn two_doors_on_one_opening_are_shut_while_either_is() {
    let level = rooms(0.0, &[&[2.0]]);
    let mut net = net(&[&level]);
    for (one, two, open) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        door(&mut net, 1, one, at(2.0));
        door(&mut net, 2, two, at(2.0));
        assert_eq!(through(&net).is_some(), open, "{one} {two}");
    }
    door(&mut net, 2, false, at(2.0));
    net.keep_doors(|id| id == 1);
    assert_eq!(
        through(&net),
        Some(2.0),
        "a door that is gone shuts nothing"
    );
}

#[test]
fn a_door_stays_where_it_was_first_seen_and_follows_its_own_box() {
    let level = rooms(0.0, &[&[2.0, 8.0]]);
    let mut net = net(&[&level]);
    door(&mut net, 1, false, at(2.0));
    door(&mut net, 1, false, at(8.0));
    assert_eq!(
        through(&net),
        Some(8.0),
        "the leaf swung, the doorway did not"
    );
    let size = Vec3::new(0.4, 2.0, 1.2);
    net.set_door(1, false, Vec3::Z * 6.0, size, || {
        unreachable!("placed once")
    });
    assert_eq!(through(&net), Some(2.0), "its box moved to the other");
    net.forget_doors();
    door(&mut net, 1, false, at(2.0));
    assert_eq!(
        through(&net),
        Some(8.0),
        "a new Play takes it where it stands"
    );
}

#[test]
fn only_a_search_that_reached_the_door_is_out_of_date() {
    let level = rooms(0.0, &[&[2.0], &[5.0], &[5.0]]);
    let mut net = net(&[&level]);
    let far = Vec3::new(30.0, 1.0, 5.0);
    door(&mut net, 1, true, at(2.0));
    door(&mut net, 2, true, far);
    let mut search = Search::default();
    let seen = net.seen_from(FROM, 8, &walled(TWO));
    search.begin(&net, FROM, &seen, 9.0);
    search.go_on(&net, usize::MAX);
    door(&mut net, 2, false, far);
    assert!(search.holds(&net), "two rooms on");
    door(&mut net, 1, false, at(2.0));
    assert!(!search.holds(&net));
}

#[test]
fn a_door_over_no_opening_is_told_once() {
    let level = rooms(0.0, &[&[2.0]]);
    let mut net = net(&[&level]);
    door(&mut net, 1, true, at(2.0));
    door(&mut net, 2, true, at(8.0));
    net.set_door(3, false, Vec3::ZERO, Vec3::ONE, || {
        Mat4::from_scale(Vec3::ZERO)
    });
    assert_eq!(net.idle_doors(), [2, 3]);
    assert!(net.idle_doors().is_empty());
}

#[test]
fn a_scene_that_comes_while_a_door_is_shut_has_its_links_shut_too() {
    let mut net = Net::default();
    let across = |net: &mut Net, open| {
        let amid = || Mat4::from_translation(Vec3::new(15.0, 1.0, 5.0));
        net.set_door(1, open, Vec3::ZERO, Vec3::new(0.4, 3.0, 12.0), amid);
    };
    across(&mut net, false);
    let level = rooms(0.0, &[&[2.0], &[2.0]]);
    net.follow(&[&level]);
    let to = Vec3::new(27.0, 1.0, 2.5);
    let clear = walled(&[(10.0, 2.0), (20.0, 2.0)]);
    assert!(
        way(&net, FROM, to, &clear).is_none(),
        "amid the middle room"
    );
    across(&mut net, true);
    assert!(way(&net, FROM, to, &clear).is_some());
}

#[test]
fn a_door_is_judged_only_once_there_are_paths() {
    let mut net = Net::default();
    door(&mut net, 1, true, Vec3::new(5.0, 1.0, 9.5));
    assert!(net.idle_doors().is_empty(), "nothing to be over yet");
    net.follow(&[&rooms(0.0, &[&[5.0]])]);
    assert_eq!(net.idle_doors(), [1]);
}
