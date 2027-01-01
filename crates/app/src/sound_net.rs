//! The loaded scenes' sound paths as one net: the sim's, kept on the tick whatever the audio is
//! set to. The audio's routes and the perceivers' hearing read it.

use glam::Vec3;
use rusty_acoustics::net::Net;
use rusty_acoustics::Solid;
use rusty_components::PhysicsMaterial;
use rusty_physics::PhysicsWorld;
use rusty_scene::sound_paths::blocks_routes;
use rusty_scene::{physics_material, Scene};

use crate::resources::Resources;
use crate::world::World;

/// A tick.
const JOIN_RAYS: usize = 8;

/// Whether anything static but `skip` is between two places.
pub(crate) fn is_walled(
    scene: &Scene,
    physics: Option<&PhysicsWorld>,
    (from, to): (Vec3, Vec3),
    skip: &[u32],
) -> bool {
    let blocks = blocks(scene, skip);
    physics.is_some_and(|p| p.segment_hit(from, to, blocks).is_some())
}

pub(crate) fn blocks<'a>(scene: &'a Scene, skip: &'a [u32]) -> impl Fn(u32) -> bool + 'a {
    move |id| !skip.contains(&id) && blocks_routes(scene, id)
}

/// In no order.
pub(crate) fn solids(
    scene: &Scene,
    physics: Option<&PhysicsWorld>,
    (from, to): (Vec3, Vec3),
    accept: impl Fn(u32) -> bool,
) -> Vec<Solid> {
    let mut solids = Vec::new();
    let Some(physics) = physics else {
        return solids;
    };
    physics.solids_between(from, to, accept, |s| {
        // A `CharacterController`'s capsule is solid with no `Collider` to ask.
        let material = (scene.world.collider(s.id)).map_or_else(PhysicsMaterial::default, |c| {
            physics_material::effective(&c)
        });
        let blocking = material.sound_blocking;
        if blocking > 0.0 {
            solids.push(Solid {
                enter: s.enter,
                exit: s.exit,
                slant: s.slant,
                blocking,
            });
        }
    });
    solids
}

/// After physics took in the scenes that joined.
pub(crate) fn follow_sound_net(world: &mut World, res: &mut Resources) {
    follow(world, res);
    let (scene, physics) = (world.scene.borrow(), res.physics.borrow());
    let offset = scene.loaded.origin.offset_f32();
    let clear = |a: Vec3, b: Vec3| {
        let ends = (a - offset, b - offset);
        !is_walled(&scene, physics.as_ref(), ends, &[])
    };
    res.sound_net.borrow_mut().join(&clear, JOIN_RAYS);
}

/// What plays on start is heard by it.
pub(crate) fn start_sound_net(world: &mut World, res: &mut Resources) {
    follow(world, res);
}

pub(crate) fn follow(world: &World, res: &Resources) {
    let scene = world.scene.borrow();
    let sets = scene.sound_paths_sets();
    let mut loaded: Vec<_> = (sets.iter())
        .filter_map(|(handle, paths)| Some((*handle, paths.as_ref()?)))
        .collect();
    let net = &mut *res.sound_net.borrow_mut();
    // A ray would go through the walls of a scene physics has not taken in yet.
    let behind = (res.physics.borrow().as_ref()).is_some_and(PhysicsWorld::casts_miss_joined);
    loaded.retain(|l| !behind || net.has(l.1));
    net.follow(&loaded.iter().map(|l| l.1).collect::<Vec<_>>());
    follow_doors(net, &scene);
    if behind {
        return;
    }
    for id in net.idle_doors() {
        if loaded.iter().any(|l| scene.member_of_handle(id, l.0)) {
            let name = scene.world.name(id).map(|n| n.clone()).unwrap_or_default();
            log::warn!(
                "[Audio] the AudioPortal on '{name}' is over no opening of the sound paths: \
                 shutting it changes nothing. Move its box onto the doorway, or bake again if \
                 the doorway is newer than the paths."
            );
        }
    }
}

fn follow_doors(net: &mut Net, scene: &Scene) {
    let world = &scene.world;
    let mut doors = world.ids_with_audio_portal();
    doors.sort_unstable();
    net.keep_doors(|id| doors.binary_search(&id).is_ok());
    for &id in &doors {
        if let Some(door) = world.audio_portal(id) {
            let placed = || scene.authored_placement(id);
            // An inactive one shuts nothing, and keeps the place it was first taken at.
            let open = door.open || !world.is_active_in_hierarchy(id);
            net.set_door(id, open, door.center, door.size, placed);
        }
    }
}

pub(crate) fn forget(res: &Resources) {
    *res.sound_net.borrow_mut() = Net::default();
}
