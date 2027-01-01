use super::*;

const FROM: Vec3 = Vec3::new(3.0, 1.0, 8.0);
const TO: Vec3 = Vec3::new(37.0, 1.0, 8.0);
/// Between the two scenes, at x = 20, there is a doorway none of their files has.
const DOORS: &[(f32, f32)] = &[(10.0, 5.0), (20.0, 5.0), (30.0, 5.0)];

fn pair() -> [Arc<SoundPaths>; 2] {
    [rooms(0.0, &[&[5.0]]), rooms(20.0, &[&[5.0]])]
}

fn joined(net: &mut Net) {
    for _ in 0..50 {
        net.join(&walled(DOORS), 8);
    }
}

fn length(net: &Net) -> Option<f32> {
    way(net, FROM, TO, &walled(DOORS)).map(|r| r.between(FROM, TO).length)
}

#[test]
fn two_scenes_that_touch_are_joined_a_few_rays_at_a_time() {
    let [a, b] = pair();
    let mut net = net(&[&a, &b]);
    assert_eq!(length(&net), None, "not looked for yet");
    let rays = std::cell::Cell::new(0);
    let clear = walled(DOORS);
    let counted = |a: Vec3, b: Vec3| {
        rays.set(rays.get() + 1);
        clear(a, b)
    };
    net.join(&counted, 2);
    assert_eq!(rays.get(), 2);
    joined(&mut net);
    let length = length(&net).unwrap();
    assert!(length > 34.0 && length < 40.0, "{length}");
    rays.set(0);
    net.join(&counted, 8);
    assert_eq!(rays.get(), 0, "joined already");
}

#[test]
fn a_scene_that_goes_takes_its_routes_and_leaves_the_others() {
    let [a, b] = pair();
    let mut net = net(&[&a, &b]);
    joined(&mut net);
    let near = Vec3::new(17.0, 1.0, 8.0);
    let held = way(&net, FROM, near, &walled(DOORS)).unwrap();
    let across = way(&net, FROM, TO, &walled(DOORS)).unwrap();
    net.follow(&[&a]);
    assert_eq!(length(&net), None);
    assert!(held.is_open(&net) && !across.is_open(&net));
    net.follow(&[&a, &b]);
    joined(&mut net);
    assert!(length(&net).is_some(), "and back");
}

#[test]
fn a_door_on_the_border_shuts_the_join() {
    let [a, b] = pair();
    let mut net = net(&[&a, &b]);
    let border = Vec3::new(20.0, 1.0, 5.0);
    door(&mut net, 1, true, border);
    assert!(net.idle_doors().is_empty(), "not judged before the join");
    joined(&mut net);
    assert!(net.idle_doors().is_empty(), "over the join");
    door(&mut net, 1, false, border);
    assert_eq!(length(&net), None);
    door(&mut net, 1, true, border);
    assert!(length(&net).is_some());
}

#[test]
fn a_wall_between_two_scenes_joins_nothing() {
    let [a, b] = pair();
    let mut net = net(&[&a, &b]);
    for _ in 0..50 {
        net.join(&walled(&[(10.0, 5.0), (30.0, 5.0)]), 8);
    }
    assert_eq!(length(&net), None);
}
