//! Where the screen alone would mislead: the march hands over to the ray, and mends an edge it
//! stepped past.

use glam::Vec3;

use super::super::super::custom_gpu_tests::slab;
use super::super::{ball, camera, glow};
use super::{flag, solid, traced, Shown, NO_WALL, SIDE};
use rusty_components::{MaterialAsset, MaterialComponent, RefractionModel};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Camera;

#[test]
fn gpu_a_thing_hidden_behind_another_shows_where_the_bent_ray_reaches_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = ball(traced(RefractionModel::Sphere), NO_WALL);
    let front = (Vec3::new(1.1, 0.0, 1.0), Vec3::new(0.52, 1.6, 0.1));
    let front = slab(&mut scene, "Front", front, glow([0.0, 0.0, 1.0]));
    scene.world.set_static(front, true);
    let behind = (Vec3::new(3.0, 0.0, -6.0), Vec3::new(1.2, 4.0, 0.1));
    solid(&mut scene, "Hidden", behind, true);
    // Seen past both, where a march that went on would end.
    let back = (Vec3::new(0.0, 0.0, -20.0), Vec3::new(80.0, 40.0, 0.1));
    let back = slab(&mut scene, "Back", back, glow([0.0, 1.0, 0.0]));
    scene.world.set_static(back, true);
    r.quality.ray_traced_refraction.trace_resolution_divisor = 1;
    let mut eye = camera();
    eye.fov = 75.0;
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &eye);
    let [through, _] = shown.reds();
    assert!(through > 4, "through the glass: {through}");
    flag(&mut scene, false);
    shown.draw(&mut r, &scene, &eye);
    assert_eq!(shown.reds(), [0, 0], "hidden from the eye");
}

/// How far apart the rows two columns beside each other meet the table's red at are, at most.
fn teeth(px: &[u8], side: usize) -> usize {
    let red = |x: usize, y: usize| px[(y * side + x) * 4] > 120;
    let edge = |x: usize| (side / 2..side * 3 / 4).find(|&y| red(x, y));
    let middle = side * 2 / 5..side * 3 / 5;
    let edges: Vec<_> = middle.filter_map(edge).collect();
    assert!(edges.len() > 8, "the table shows: {edges:?}");
    eprintln!("[refraction] the table's edge: {edges:?}");
    edges.windows(2).map(|e| e[0].abs_diff(e[1])).max().unwrap()
}

#[test]
fn gpu_the_edge_of_a_table_seen_through_the_glass_has_no_teeth() {
    const CLOSE: u32 = 480;
    let Some(mut r) = crate::test_gpu::headless_or_skip(CLOSE, CLOSE) else {
        return;
    };
    // As small as a real glass: the march's steps are long beside it.
    const SMALL: f32 = 0.04;
    let look = MaterialAsset {
        thickness: 2.0 * SMALL,
        ..traced(RefractionModel::Sphere)
    };
    let mut scene = ball(look, NO_WALL);
    let round = scene.find_entity_by_name("Ball").unwrap();
    scene.world.set_active(round, false);
    let tall = create_entity(&mut scene, "Glass", Some(Primitive::Cylinder));
    scene.world.transform_mut(tall).unwrap().scale = SMALL * Vec3::new(2.0, 3.0, 2.0);
    let worn = MaterialComponent::new("ball".to_owned());
    scene.world.set_material(tall, Some(worn));
    let table = (Vec3::new(0.0, -1.6, 0.0), Vec3::new(60.0, 0.1, 20.0));
    solid(
        &mut scene,
        "Table",
        (table.0 * SMALL, table.1 * SMALL),
        true,
    );
    // What a march that steps over the edge meets.
    let floor = (Vec3::new(0.0, -12.0, -60.0), Vec3::new(400.0, 0.1, 200.0));
    let floor = (floor.0 * SMALL, floor.1 * SMALL);
    let floor = slab(&mut scene, "Floor", floor, glow([0.0, 1.0, 0.0]));
    scene.world.set_static(floor, true);
    let mut shown = Shown::sized(&r, CLOSE);
    let eye = Camera::new(SMALL * Vec3::new(0.0, 2.0, 7.5), -90.0, -15.0);
    shown.draw(&mut r, &scene, &eye);
    assert!(teeth(&shown.px, CLOSE as usize) <= 1);
}
