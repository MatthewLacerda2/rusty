pub(crate) use rusty_postfx::params::*;

use rusty_components::{CameraComponent, PostProcessingComponent};
use rusty_scene::camera::camera_volume;
use rusty_scene::Scene;

pub(crate) fn borrow_post_source(scene: &Scene, id: Option<u32>) -> PostGuards<'_> {
    PostGuards {
        camera: id.and_then(|id| scene.world.camera(id)),
        volume: id.and_then(|id| camera_volume(scene, id)),
    }
}

pub(crate) struct PostGuards<'w> {
    camera: Option<rusty_ecs::CompRef<'w, CameraComponent>>,
    volume: Option<rusty_ecs::CompRef<'w, PostProcessingComponent>>,
}

impl PostGuards<'_> {
    pub(crate) fn source(&self) -> PostSource<'_> {
        PostSource {
            camera: self.camera.as_deref(),
            volume: self.volume.as_deref(),
        }
    }
}

#[cfg(test)]
#[path = "params_tests.rs"]
mod tests;
