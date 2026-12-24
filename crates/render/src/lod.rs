use std::collections::{BTreeMap, HashSet};

use glam::Mat4;

use rusty_components::{LodGroupComponent, Projection};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};

/// `InstanceData::proxy_volume`'s top 4 bits hold the level.
pub(crate) const LEVEL_SHIFT: u32 = 28;
const LEVEL_CAP: usize = 14;

/// `InstanceData::proxy_volume`'s bit under the level: a translucent that TAA's `Auto` reactivity
/// leaves to the history. Mirrored by `stands_still` in `forward/bindings.wgsl`.
pub(crate) const STILL: u32 = 1 << 27;

/// `InstanceData::proxy_volume` for one mesh: the volume's base in the low bits, its level + 1
/// on top.
pub(crate) fn packed_proxy(volume: u32, level: Option<usize>) -> u32 {
    debug_assert!(
        volume < STILL,
        "a proxy volume's base {volume} reaches the bits above it"
    );
    volume | level.map_or(0, |i| (i.min(LEVEL_CAP) as u32 + 1) << LEVEL_SHIFT)
}

#[derive(Debug, Default)]
pub(crate) struct LodSelection {
    hidden: HashSet<u32>,
    /// Each shown renderer's level, filled only under `LodLevel`.
    levels: BTreeMap<u32, usize>,
}

impl LodSelection {
    pub(crate) fn for_camera(scene: &Scene, cam: &Camera) -> Self {
        Self::build(scene, false, |group, world| {
            let height = screen_height(group.size * max_scale(world), cam, world);
            group.level_at(height)
        })
    }

    /// `for_camera`, also keeping levels under `LodLevel`.
    pub(crate) fn for_view(scene: &Scene, cam: &Camera, mode: ViewMode) -> Self {
        let track = mode == ViewMode::LOD_LEVEL;
        Self::build(scene, track, |group, world| {
            let height = screen_height(group.size * max_scale(world), cam, world);
            group.level_at(height)
        })
    }

    pub(crate) fn finest(scene: &Scene) -> Self {
        Self::build(scene, false, |_, _| Some(0))
    }

    /// The level a renderer shows, `None` for a mesh in no LOD Group or outside `LodLevel`.
    pub(crate) fn level(&self, id: u32) -> Option<usize> {
        self.levels.get(&id).copied()
    }

    /// The renderers with a level to show.
    pub(crate) fn levelled(&self) -> impl Iterator<Item = u32> + '_ {
        self.levels.keys().copied()
    }

    pub(crate) fn hides(&self, id: u32) -> bool {
        !self.hidden.is_empty() && self.hidden.contains(&id)
    }

    /// The renderers it hides, in no order.
    pub(crate) fn hidden(&self) -> impl Iterator<Item = u32> + '_ {
        self.hidden.iter().copied()
    }

    fn build(
        scene: &Scene,
        track: bool,
        pick: impl Fn(&LodGroupComponent, Mat4) -> Option<usize>,
    ) -> Self {
        let mut hidden = HashSet::new();
        let mut levels = BTreeMap::new();
        for id in scene.world.ids_with_lod_group() {
            if !scene.world.is_active_in_hierarchy(id) {
                continue;
            }
            let Some(group) = scene.world.lod_group(id) else {
                continue;
            };
            let picked = pick(&group, scene.world.local_to_world(id));
            let shown = picked.and_then(|i| group.levels.get(i).map(|l| (i, l)));
            let keep = |r: &u32| shown.is_some_and(|(_, l)| l.renderers.contains(r));
            hidden.extend(group.renderers().filter(|r| !keep(r)));
            if let (true, Some((i, level))) = (track, shown) {
                levels.extend(level.renderers.iter().map(|&r| (r, i)));
            }
        }
        Self { hidden, levels }
    }
}

pub(crate) fn screen_height(size: f32, cam: &Camera, world: Mat4) -> f32 {
    let distance = world.w_axis.truncate().distance(cam.position);
    relative_height(size, distance, cam.fov, cam.projection)
}

pub(crate) fn relative_height(size: f32, distance: f32, fov: f32, projection: Projection) -> f32 {
    if let Projection::Orthographic { size: half } = projection {
        return size / (2.0 * half);
    }
    let half_fov = (fov.to_radians() * 0.5).tan();
    match distance * half_fov {
        d if d > 0.0 => size / (2.0 * d),
        _ => f32::INFINITY,
    }
}

pub(crate) fn max_scale(world: Mat4) -> f32 {
    let axes = [world.x_axis, world.y_axis, world.z_axis];
    axes.iter()
        .map(|a| a.truncate().length())
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "lod_tests.rs"]
mod lod_tests;

#[cfg(test)]
#[path = "lod_gpu_tests.rs"]
mod lod_gpu_tests;
