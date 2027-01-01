use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::GameWorld;
use rusty_navigation::test_support::{add_box, add_floor};
use rusty_navigation::NavigationGraph;
use rusty_scene::sound_paths::collider_inputs;
use rusty_scene::Scene;
use rusty_test_support::logs;

/// A floor and a crate, with sound paths found from them.
fn baked() -> (Scene, u32) {
    let mut scene = Scene::new();
    add_floor(&mut scene, -4.0, 4.0, -4.0, 4.0);
    let crate_id = add_box(&mut scene, Vec3::ZERO, Vec3::ONE);
    let mut paths = rusty_acoustics::SoundPaths::default();
    paths.from.colliders = collider_inputs(&scene).1;
    scene.put_baked_sound_paths(Some(paths));
    (scene, crate_id)
}

/// Plays a few ticks, stops; what it warned of the sound paths.
fn play(scene: Scene) -> (Vec<String>, bool) {
    logs::init();
    logs::take();
    let mut gw = GameWorld::new(
        Rc::new(RefCell::new(scene)),
        Default::default(),
        Rc::new(RefCell::new(NavigationGraph::new(
            -1.0, 1.0, -1.0, 1.0, 1.0,
        ))),
        Default::default(),
    );
    gw.set_playing(true);
    for _ in 0..3 {
        gw.tick(1.0 / 60.0);
    }
    gw.set_playing(false);
    gw.tick(1.0 / 60.0);
    let kept = gw.scene().borrow().sound_paths.is_some();
    let lines = logs::take().into_iter();
    (lines.filter(|l| l.contains("sound paths")).collect(), kept)
}

#[test]
fn play_names_what_changed_since_the_bake_once_and_keeps_the_paths() {
    let (scene, _) = baked();
    assert_eq!(play(scene), (vec![], true), "current");
    let (mut scene, crate_id) = baked();
    scene.world.transform_mut(crate_id).unwrap().position.x += 2.0;
    let (lines, kept) = play(scene);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("1 static collider moved"), "{lines:?}");
    assert!(kept);
}
