//! The point lights the particles carry, gathered each frame into the clustered lights. They are
//! the picture's only: no entity, no shadow, and no bake or surface cache sees them.

use crate::clusters::LocalLight;
use rusty_scene::Scene;

/// Every active emitter's, or none for a bake's capture.
pub(crate) fn particle_lights(scene: &Scene, capture: bool) -> Vec<LocalLight> {
    let mut lights = Vec::new();
    if capture {
        return lights;
    }
    for id in scene.world.ids_with_particles() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let Some(emitter) = scene.world.particles(id) else {
            continue;
        };
        lights.extend(
            emitter
                .particle_lights()
                .map(|l| LocalLight::point(l.position, l.color, l.intensity, l.range)),
        );
    }
    lights
}

#[cfg(test)]
#[path = "lights_gpu_tests.rs"]
mod gpu_tests;
