use crate::{GameWorld, Resources, World};

impl GameWorld {
    /// The host reads each coming sky off the tick, and answers `Scene::coming_sky`.
    pub fn read_skies_ahead(&mut self) {
        self.resources.skies_ahead = true;
    }
}

/// After every script, so a fade asked for this tick begins on it. Headless, the read is waited
/// for here: what a run draws never depends on its timing.
pub(crate) fn fade_sky(world: &mut World, res: &mut Resources) {
    let mut scene = world.scene.borrow_mut();
    scene.tick_sky_fade(res.frame_dt);
    if res.skies_ahead {
        return;
    }
    let read = scene.coming_sky();
    let read = read.map(|p| p.is_empty() || rusty_scene::read_sky(p));
    if let Some(read) = read {
        scene.sky_loaded(read);
    }
}
