use glam::{Quat, Vec3};

use super::gpu_fixture::{meadow, red, shot, walker};
use crate::motion::gpu_fixture::{H, W};
use crate::test_gpu::headless_or_skip;
use rusty_scene::Camera;

#[test]
fn gpu_clumps_are_drawn_and_counted_and_density_0_draws_nothing() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let (scene, ground) = meadow(4.0);
    let (px, n) = shot(&mut r, &scene, &walker());
    assert!(red(&px) > 300, "{}", red(&px));
    assert!(n.grass_clumps > 500 && n.grass_clumps < 6400, "{n:?}");
    let mut bare = scene;
    bare.world.grass_renderer_mut(ground).unwrap().density = 0.0;
    let (px, none) = shot(&mut r, &bare, &walker());
    assert_eq!((red(&px), none.grass_clumps), (0, 0));
    assert_eq!(n.triangles - none.triangles, u64::from(n.grass_clumps) * 12);
    bare.world.set_grass_renderer(ground, None);
    let (without, _) = shot(&mut r, &bare, &walker());
    assert_eq!(px, without, "density 0 is no grass at all");
}

#[test]
fn gpu_cells_behind_the_camera_or_past_the_distance_are_not_drawn() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let (mut scene, ground) = meadow(4.0);
    scene.world.set_static(ground, true);
    let (_, ahead) = shot(&mut r, &scene, &walker());
    r.capture.static_only = true;
    let (_, baked) = shot(&mut r, &scene, &walker());
    assert_eq!(baked.grass_clumps, 0, "a bake sees none");
    r.capture.static_only = false;
    let away = Camera::new(Vec3::new(0.0, 1.7, -30.0), -90.0, 0.0);
    let (_, behind) = shot(&mut r, &scene, &away);
    assert_eq!(behind.grass_clumps, 0, "all of it is behind");
    let mut close = scene;
    close
        .world
        .grass_renderer_mut(ground)
        .unwrap()
        .draw_distance = 6.0;
    let (_, close) = shot(&mut r, &close, &walker());
    assert!(close.grass_clumps > 0 && close.grass_clumps < ahead.grass_clumps * 2 / 3);
}

#[test]
fn gpu_a_cell_is_grown_once_dropped_when_left_and_the_same_on_return() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let (scene, ground) = meadow(4.0);
    let (first, _) = shot(&mut r, &scene, &walker());
    let grown = r.grass.grown;
    shot(&mut r, &scene, &walker());
    assert_eq!(r.grass.grown, grown, "kept while near");
    let far = Camera::new(Vec3::new(500.0, 1.7, 0.0), -90.0, 0.0);
    for _ in 0..super::LINGER + 2 {
        shot(&mut r, &scene, &far);
    }
    assert_eq!(r.grass.ranges.used(), 0, "left: dropped");
    let (again, _) = shot(&mut r, &scene, &walker());
    assert!(r.grass.grown > grown);
    assert_eq!(first, again, "grown again, the same");
    // A streamed piece loaded again: another entity on the same ground.
    let mut reloaded = scene;
    let mut e = reloaded.world.entity_document(ground).unwrap();
    reloaded.world.set_active(ground, false);
    e.id = ground + 100;
    reloaded.world.insert_entity(e);
    let (piece, _) = shot(&mut r, &reloaded, &walker());
    assert_eq!(first, piece, "whatever its id");
}

#[test]
fn gpu_a_hidden_ground_hides_its_grass_and_a_moved_one_takes_it_along() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let (mut scene, ground) = meadow(4.0);
    let (first, _) = shot(&mut r, &scene, &walker());
    let grown = r.grass.grown;
    scene.world.transform_mut(ground).unwrap().position = Vec3::new(64.0, 2.0, -32.0);
    let mut cam = walker();
    cam.position += Vec3::new(64.0, 2.0, -32.0);
    let (moved, _) = shot(&mut r, &scene, &cam);
    assert_eq!(r.grass.grown, grown, "a slide grows nothing again");
    let apart = first
        .iter()
        .zip(&moved)
        .filter(|(a, b)| a.abs_diff(**b) > 24);
    assert!(apart.count() < first.len() / 100, "the same view, moved");
    scene.world.transform_mut(ground).unwrap().rotation = Quat::from_rotation_z(1.2);
    let (_, steep) = shot(&mut r, &scene, &cam);
    assert_eq!(steep.grass_clumps, 0, "turned past its slope");
    scene.world.transform_mut(ground).unwrap().rotation = Quat::IDENTITY;
    scene.world.set_active(ground, false);
    assert_eq!(shot(&mut r, &scene, &cam).1.grass_clumps, 0);
}
