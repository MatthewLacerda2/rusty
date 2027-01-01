use crate::resources::Resources;
use crate::world::World;
use rusty_ai::perception::{hearing, Air};

/// After physics and the post-animation pose, so the rays see where things stand now.
pub(crate) fn perceive(world: &mut World, res: &mut Resources) {
    hear(world, res);
    let physics = res.physics.borrow();
    let mut scene = world.scene.borrow_mut();
    rusty_ai::perception::step(
        &mut scene,
        physics.as_ref(),
        &mut res.sight_rays,
        res.frame_dt,
    );
}

pub(crate) fn dispatch_perception_updates(world: &mut World, res: &mut Resources) {
    let updates = rusty_ai::perception::drain_updates(&mut world.scene.borrow_mut());
    res.script_manager.dispatch_perception_updates(&updates);
}

/// Every Play starts the round-robin from the first pair, so two runs trace the same
/// pairs on the same ticks.
pub(crate) fn reset_sight_rays(_world: &mut World, res: &mut Resources) {
    res.sight_rays.reset();
}

fn hear(world: &mut World, res: &mut Resources) {
    let noises = res.script_manager.noises_cell();
    if noises.borrow().is_empty() {
        return;
    }
    let heard = {
        let (scene, physics) = (world.scene.borrow(), res.physics.borrow());
        let walls = |from, to, skip: &[u32]| {
            crate::sound_net::is_walled(&scene, physics.as_ref(), (from, to), skip)
        };
        let solids = |from, to, skip: &[u32]| {
            let blocks = crate::sound_net::blocks(&scene, skip);
            crate::sound_net::solids(&scene, physics.as_ref(), (from, to), blocks)
        };
        let air = Air {
            net: &res.sound_net.borrow(),
            offset: scene.loaded.origin.offset_f32(),
            walls: &walls,
            solids: &solids,
        };
        noises.borrow_mut().serve(&scene, air)
    };
    hearing::tell(&mut world.scene.borrow_mut(), heard);
}
