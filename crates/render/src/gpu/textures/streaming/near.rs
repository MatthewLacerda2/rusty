//! The share of the view's height a metre of an object can cover, at its nearest part.

use glam::{Mat4, Vec3};

use crate::lod::Lens;
use crate::{Frustum, Renderer};
use rusty_components::rendering::camera::Projection;
use rusty_scene::Camera;

type Box3 = (Vec3, Vec3);

#[derive(Clone, Copy, Debug)]
pub(crate) struct NearView {
    eye: Vec3,
    forward: Vec3,
    near: f32,
    /// [`Frustum::corner`].
    corner: f32,
    parallel: bool,
    /// One metre ahead, facing the ray at the view's corner.
    metre: f32,
}

impl NearView {
    pub(super) fn of(cam: &Camera, frustum: &Frustum) -> Self {
        let forward = cam.forward();
        let corner = frustum.corner(forward);
        Self {
            eye: cam.position,
            forward,
            near: cam.near,
            corner,
            parallel: matches!(cam.projection, Projection::Orthographic { .. }),
            metre: Lens::of(cam).relative_height(1.0, 1.0) / corner,
        }
    }

    /// `placed`: the object's own box and matrix, where its bounds are only those.
    pub(crate) fn part(&self, bounds: Box3, placed: Option<(Box3, Mat4)>) -> Part<'_> {
        Part {
            view: self,
            metre: self.over(self.boxed(bounds)),
            size: (bounds.1 - bounds.0).max_element(),
            placed,
        }
    }

    fn anywhere(&self) -> Part<'_> {
        Part {
            view: self,
            metre: self.over(0.0),
            size: f32::INFINITY,
            placed: None,
        }
    }

    fn over(&self, depth: f32) -> f32 {
        match self.parallel {
            true => self.metre,
            false => self.metre / depth.max(self.near),
        }
    }

    /// The least of a visible point `distance` or more off.
    fn depth(&self, distance: f32, ahead: f32) -> f32 {
        ahead.max(distance * self.corner)
    }

    fn boxed(&self, (min, max): Box3) -> f32 {
        let half = (max - min) * 0.5;
        let ahead = ((min + max) * 0.5 - self.eye).dot(self.forward) - half.dot(self.forward.abs());
        self.depth(self.eye.distance(self.eye.clamp(min, max)), ahead)
    }

    /// A long wall at an angle has a world box that takes in the street beside it.
    fn turned(&self, ((min, max), world): (Box3, Mat4)) -> f32 {
        let from = world.transform_point3((min + max) * 0.5) - self.eye;
        let half = (max - min) * 0.5;
        let axes = [world.x_axis, world.y_axis, world.z_axis].map(|a| a.truncate());
        let sides = [axes[0] * half.x, axes[1] * half.y, axes[2] * half.z];
        let reach = |along: Vec3| sides.iter().map(|s| s.dot(along).abs()).sum::<f32>();
        // Beyond one pair of faces is outside the box, sheared or not.
        let distance = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| {
            let face = axes[a].cross(axes[b]).normalize_or_zero();
            from.dot(face).abs() - reach(face)
        });
        let distance = distance.into_iter().fold(0.0, f32::max);
        self.depth(distance, from.dot(self.forward) - reach(self.forward))
    }
}

pub(crate) struct Part<'a> {
    view: &'a NearView,
    metre: f32,
    size: f32,
    placed: Option<(Box3, Mat4)>,
}

impl Part<'_> {
    fn refine(&mut self) {
        if let Some(placed) = self.placed.take() {
            let turned = self.view.over(self.view.turned(placed));
            self.metre = self.metre.min(turned);
        }
    }
}

/// The most the objects of one draw show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Worn {
    pub metre: f32,
    /// One turn of UV0.
    pub uv: [f32; 2],
    pub whole: f32,
}

impl Worn {
    pub(crate) fn add(&mut self, part: &mut Part, metres: [f32; 2]) {
        // The dearer measure only where it can matter.
        if self.most(part, metres) != *self {
            part.refine();
            *self = self.most(part, metres);
        }
    }

    fn most(&self, part: &Part, metres: [f32; 2]) -> Self {
        let uv = |i: usize| self.uv[i].max(metres[i] * part.metre);
        Self {
            metre: self.metre.max(part.metre),
            uv: [uv(0), uv(1)],
            whole: self.whole.max(part.size * part.metre),
        }
    }
}

impl Renderer {
    pub(crate) fn near_view(&self, cam: &Camera, frustum: &Frustum) -> Option<NearView> {
        let measures = self.streams_textures() && !self.capture.static_only;
        measures.then(|| NearView::of(cam, frustum))
    }

    pub(crate) fn see_object(
        &mut self,
        scene: &rusty_scene::Scene,
        (id, object, bounds): (u32, &crate::scene::RenderObject, Option<Box3>),
        near: &NearView,
    ) {
        let still = !object.palette && object.lean == 0.0;
        let placed = still.then_some((object.local_aabb, object.world));
        let mut part = bounds.map_or_else(|| near.anywhere(), |b| near.part(b, placed));
        let mesh = object.palette.then(|| scene.world.mesh(id)).flatten();
        let palette = mesh.as_ref().map_or(&[][..], |m| m.active_palette());
        let bones = palette.iter().map(|&bone| crate::lod::max_scale(bone));
        let stretch = bones.reduce(f32::max).unwrap_or(1.0);
        for slot in &object.slots {
            let mut worn = Worn::default();
            worn.add(&mut part, slot.uv_metres.map(|m| m * stretch));
            self.see(&slot.key, &worn);
        }
    }
}

#[cfg(test)]
#[path = "near_tests.rs"]
mod tests;
