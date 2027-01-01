//! What the sound paths hear of the World: the scenes loaded, the doors, the static walls.

use std::cell::RefCell;
use std::rc::Rc;

use crate::resources::Resources;
use crate::world::World;
use rusty_audio::occlusion::routes::Walls;
use rusty_physics::PhysicsWorld;
use rusty_scene::sound_paths::blocks_routes;
use rusty_scene::{game_camera_from_scene, Scene};

pub(crate) fn walls(
    scene: Rc<RefCell<Scene>>,
    physics: Rc<RefCell<Option<PhysicsWorld>>>,
) -> Walls {
    Box::new(move |from, to| {
        let (Ok(scene), Ok(physics)) = (scene.try_borrow(), physics.try_borrow()) else {
            return false;
        };
        let hit = |p: &PhysicsWorld| p.segment_hit(from, to, |id| blocks_routes(&scene, id));
        physics.as_ref().and_then(hit).is_some()
    })
}

/// Doors stand where Play, or a new scene, finds them.
pub(crate) fn forget_doors(_world: &mut World, res: &mut Resources) {
    res.audio.borrow_mut().routes_mut().net_mut().forget_doors();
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
    let sets = scene.sound_paths_sets();
    let loaded: Vec<_> = (sets.iter())
        .filter_map(|(handle, paths)| Some((*handle, paths.as_ref()?)))
        .collect();
    let mut audio = res.audio.borrow_mut();
    let routes = audio.routes_mut();
    if loaded.is_empty() && routes.is_empty() {
        return;
    }
    routes.set_offset(scene.loaded.origin.offset_f32());
    let net = routes.net_mut();
    net.follow(&loaded.iter().map(|l| l.1).collect::<Vec<_>>());
    let world = &scene.world;
    let mut doors = world.ids_with_audio_portal();
    doors.retain(|&id| world.is_active_in_hierarchy(id));
    doors.sort_unstable();
    net.keep_doors(|id| doors.binary_search(&id).is_ok());
    for &id in &doors {
        if let Some(door) = world.audio_portal(id) {
            let placed = || scene.authored_placement(id);
            net.set_door(id, door.open, door.center, door.size, placed);
        }
    }
    for id in net.idle_doors() {
        if loaded.iter().any(|l| scene.member_of_handle(id, l.0)) {
            let name = world.name(id).map(|n| n.clone()).unwrap_or_default();
            log::warn!(
                "[Audio] the AudioPortal on '{name}' is over no opening of the sound paths: \
                 shutting it changes nothing. Move its box onto the doorway, or bake again if \
                 the doorway is newer than the paths."
            );
        }
    }
}
