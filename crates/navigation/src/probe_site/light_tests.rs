use glam::Vec3;

use super::light_on_nav;
use rusty_lighting::placement::test_level::block;
use rusty_lighting::placement::test_sites::{roofed_house, yard};
#[test]
fn light_probes_are_finer_where_an_actor_walks_by_a_wall() {
    let mut scene = yard();
    roofed_house(&mut scene);
    let probes = light_on_nav(&scene, &[]);
    let on_ground = |near: bool| {
        let by_house = |p: &&Vec3| (p.abs().max(Vec3::Y * 8.0).max_element() < 9.0) == near;
        let outside = probes.iter().filter(|p| p.x.abs().max(p.z.abs()) > 7.0);
        outside.filter(|p| p.y < 3.0).filter(by_house).count() as f32
    };
    // Square metres: the ring 2 m about the house, and the yard past it.
    let (near, far) = (on_ground(true) / 128.0, on_ground(false) / 576.0);
    assert!(near > far * 2.0, "{near} to {far}");
}

#[test]
fn a_closed_room_no_actor_reaches_has_no_light_probe() {
    let mut scene = yard();
    let (o, i, h) = (5.0, 4.8, 3.0);
    block(&mut scene, Vec3::new(-o, 0.0, i), Vec3::new(o, h, o));
    block(&mut scene, Vec3::new(-o, 0.0, -o), Vec3::new(o, h, -i));
    block(&mut scene, Vec3::new(-o, 0.0, -i), Vec3::new(-i, h, i));
    block(&mut scene, Vec3::new(i, 0.0, -i), Vec3::new(o, h, i));
    block(&mut scene, Vec3::new(-o, h, -o), Vec3::new(o, h + 0.2, o));
    let inside = |p: &&Vec3| p.x.abs() < i && p.z.abs() < i && p.y < h;
    let probes = light_on_nav(&scene, &[]);
    assert!(!probes.is_empty());
    assert_eq!(probes.iter().find(inside), None);
    let sentry = light_on_nav(&scene, &[Vec3::new(0.0, 0.1, 0.0)]);
    assert!(sentry.iter().any(|p| inside(&p)), "one stands in it");
}
