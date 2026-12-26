use glam::{Mat4, Vec3};

use crate::lod::{max_scale, Lens};
use rusty_components::MeshComponent;
use rusty_scene::Camera;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmallObjectCull {
    /// The eye and its lens, `None` to cull nothing.
    view: Option<(Vec3, Lens)>,
}

impl SmallObjectCull {
    pub(crate) fn from_camera(cam: &Camera) -> Self {
        Self {
            view: Some((cam.position, Lens::of(cam))),
        }
    }

    pub(crate) fn off() -> Self {
        Self { view: None }
    }

    #[cfg(test)]
    pub(crate) fn culls(
        &self,
        mesh: &MeshComponent,
        centre: Vec3,
        local: (Vec3, Vec3),
        world: Mat4,
    ) -> bool {
        self.culls_by(SmallLimits::of(mesh), centre, local, world)
    }

    /// The share of the view's height a world box of `size` at `centre` covers.
    pub(crate) fn share(&self, centre: Vec3, size: f32) -> Option<f32> {
        let (eye, lens) = self.view?;
        Some(lens.relative_height(size, centre.distance(eye)))
    }

    pub(crate) fn culls_by(
        &self,
        limits: SmallLimits,
        centre: Vec3,
        (min, max): (Vec3, Vec3),
        world: Mat4,
    ) -> bool {
        self.culls_sized(limits, centre, || {
            (max - min).max_element() * max_scale(world)
        })
    }

    /// [`Self::culls_by`], for an object whose longest side in the world is `size`.
    pub(crate) fn culls_sized(
        &self,
        limits: SmallLimits,
        centre: Vec3,
        size: impl FnOnce() -> f32,
    ) -> bool {
        let Some((eye, lens)) = self.view else {
            return false;
        };
        // Each limit culls only when set: one rule with `MeshComponent::culls_when_small`,
        // which the shadow caches read. Change both together.
        let distance = centre.distance(eye);
        if limits.max_draw_distance > 0.0 && distance > limits.max_draw_distance {
            return true;
        }
        limits.min_screen_size > 0.0
            && lens.relative_height(size(), distance) < limits.min_screen_size
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SmallLimits {
    pub max_draw_distance: f32,
    pub min_screen_size: f32,
}

impl SmallLimits {
    pub(crate) fn of(mesh: &MeshComponent) -> Self {
        Self {
            max_draw_distance: mesh.max_draw_distance,
            min_screen_size: mesh.min_screen_size,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod gpu_tests;

#[cfg(test)]
mod lod_gpu_tests;
