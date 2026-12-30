use glam::Vec3;

use rusty_scene::Scene;

/// Metres.
const ABOUT: f32 = 4.0;

/// The active scene's static solids' box: a loaded neighbour plans its own probes.
pub fn static_scene_aabb(scene: &Scene) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut found = false;
    for id in scene.world.ids_with_collider() {
        let world = &scene.world;
        if !world.is_static(id) || !world.is_active_in_hierarchy(id) || !scene.in_active_scene(id) {
            continue;
        }
        let collider = scene
            .world
            .collider(id)
            .expect("id came from ids_with_collider");
        if !collider.active || collider.is_trigger {
            continue;
        }
        let Some(pose) = scene.world.world_pose(id) else {
            continue;
        };
        let (cmin, cmax) = collider.calculate_world_aabb(pose);
        min = min.min(cmin);
        max = max.max(cmax);
        found = true;
    }
    found.then_some((min, max))
}

/// The active scene's box, with another loaded beside it.
pub(super) fn own_box(scene: &Scene) -> Option<(Vec3, Vec3)> {
    let several = scene.loaded.several();
    several.then(|| static_scene_aabb(scene)).flatten()
}

/// Whether a place is about that box: a loaded neighbour plans its own.
pub(super) fn is_own(own: Option<(Vec3, Vec3)>, at: Vec3) -> bool {
    own.is_none_or(|(lo, hi)| at.cmpge(lo - ABOUT).all() && at.cmple(hi + ABOUT).all())
}
