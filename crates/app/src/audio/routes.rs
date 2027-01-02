//! What the audio's routes are told of the World; the net they read is `sound_net`'s.

use std::cell::RefCell;
use std::rc::Rc;

use crate::resources::Resources;
use crate::world::World;
use rusty_audio::occlusion::routes::Walls;
use rusty_physics::PhysicsWorld;
use rusty_scene::{game_camera_from_scene, Scene};

pub(crate) fn walls(
    scene: Rc<RefCell<Scene>>,
    physics: Rc<RefCell<Option<PhysicsWorld>>>,
) -> Walls {
    Box::new(move |from, to, ignore| {
        let (Ok(scene), Ok(physics)) = (scene.try_borrow(), physics.try_borrow()) else {
            return false;
        };
        let skip = super::own(&scene, ignore);
        crate::sound_net::is_walled(&scene, physics.as_ref(), (from, to), &skip)
    })
}

/// A scene's first voices start before its first tick.
pub(super) fn before_start(world: &World, res: &Resources) {
    follow(world, res);
    let scene = world.scene.borrow();
    let listener = game_camera_from_scene(&res.camera.borrow(), &scene).position;
    res.audio.borrow_mut().listen_from(listener);
}

pub(super) fn follow(world: &World, res: &Resources) {
    let scene = world.scene.borrow();
    let baked = (scene.sound_paths_sets().iter()).any(|(_, paths)| paths.is_some());
    let mut audio = res.audio.borrow_mut();
    audio.set_level_propagation(scene.sound_propagation);
    if scene.is_playing() && audio.tell_unbaked(baked) {
        log::warn!(
            "[Audio] sound is set to travel by Paths and this level has none baked: it plays \
             Simple. Run Audio.BakePaths()."
        );
    }
    let offset = scene.loaded.origin.offset_f32();
    audio.routes_mut().set_offset(offset);
}
