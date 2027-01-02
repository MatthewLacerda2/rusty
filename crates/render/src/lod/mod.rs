mod groups;
pub(crate) mod mesh_levels;

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};

pub(crate) use groups::{fresh_stamp, Groups, LodDirty};
use groups::{Eye, Pick};
use rusty_components::{LodFade, LodShown, Projection};
use rusty_core::collections::Set;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Camera;
#[cfg(test)]
use rusty_scene::Scene;

/// `InstanceData::proxy_volume`'s top 4 bits hold the level.
pub(crate) const LEVEL_SHIFT: u32 = 28;
const LEVEL_CAP: usize = 14;

/// `InstanceData::proxy_volume`'s bit under the level: a translucent that TAA's `Auto` reactivity
/// leaves to the history. Mirrored by `stands_still` in `forward/bindings.wgsl`.
pub(crate) const STILL: u32 = 1 << 27;

/// The volume's base in the low bits, the level + 1 on top.
pub(crate) fn packed_proxy(volume: u32, level: Option<usize>) -> u32 {
    debug_assert!(
        volume < STILL,
        "a proxy volume's base {volume} reaches the bits above it"
    );
    volume | level.map_or(0, |i| (i.min(LEVEL_CAP) as u32 + 1) << LEVEL_SHIFT)
}

/// `InstanceData::motion`'s top 8 bits hold a cross-fade, as `forward/lod_fade.wgsl` reads it.
pub(crate) const FADE_SHIFT: u32 = 24;
const FADE_STEPS: f32 = 128.0;
const FADE_IN: u8 = 1 << 7;

pub(crate) fn packed_motion(motion: u32, fade: u8) -> u32 {
    debug_assert!(
        motion >> FADE_SHIFT == 0,
        "a joint index {motion} overflows the low {FADE_SHIFT} bits"
    );
    motion | u32::from(fade) << FADE_SHIFT
}

fn drawn(shown: LodShown) -> (Option<usize>, Option<(Option<usize>, u8)>) {
    let LodShown { level, fade } = shown;
    let Some(LodFade { to, left }) = fade else {
        return (level, None);
    };
    match (left * FADE_STEPS).round() as u8 {
        0 => (to, None),
        steps if steps < FADE_IN => (level, Some((to, steps))),
        _ => (level, None),
    }
}

#[derive(Debug, Default)]
pub(crate) struct LodSelection {
    pick: Arc<Pick>,
    stamp: u64,
    hidden: Set<u32>,
    fades: BTreeMap<u32, u8>,
    levels: BTreeMap<u32, usize>,
    tints: bool,
    dithers: bool,
}

impl LodSelection {
    #[cfg(test)]
    pub(crate) fn for_camera(scene: &Scene, cam: &Camera) -> Self {
        Self::for_view(&Groups::of(scene), cam, ViewMode::SHADED, true)
    }

    /// A capture passes no `fades`: nothing smooths the pattern out of a cubemap.
    pub(crate) fn for_view(groups: &Groups, cam: &Camera, mode: ViewMode, fades: bool) -> Self {
        let eye = Eye {
            at: cam.position,
            lens: Lens::of(cam),
            fades,
        };
        let levels = match mode == ViewMode::LOD_LEVEL {
            true => levels(groups, &eye),
            false => BTreeMap::new(),
        };
        Self {
            pick: Arc::new(groups.pick(&eye)),
            stamp: fresh_stamp(),
            levels,
            tints: mode == ViewMode::LOD_LEVEL,
            dithers: fades,
            ..Self::default()
        }
    }

    /// Of the camera shadows follow.
    pub(crate) fn for_shadows(groups: &mut Groups, cam: &Camera) -> Self {
        let (pick, stamp) = groups.follow_eye(Eye {
            at: cam.position,
            lens: Lens::of(cam),
            fades: true,
        });
        Self {
            pick,
            stamp,
            dithers: true,
            ..Self::default()
        }
    }

    pub(crate) fn finest(groups: &Groups) -> Self {
        Self {
            pick: groups.finest(),
            stamp: fresh_stamp(),
            ..Self::default()
        }
    }

    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    /// The level a renderer shows, `None` for a mesh in no LOD Group or outside `LodLevel`.
    pub(crate) fn level(&self, id: u32) -> Option<usize> {
        self.levels.get(&id).copied()
    }

    /// Whether the camera shows `LodLevel`.
    pub(crate) fn tints(&self) -> bool {
        self.tints
    }

    pub(crate) fn levelled(&self) -> impl Iterator<Item = u32> + '_ {
        self.levels.keys().copied()
    }

    /// 0 for one drawn whole.
    pub(crate) fn fade(&self, id: u32) -> u8 {
        let fade = self.pick.fades.get(&id).or_else(|| self.fades.get(&id));
        fade.copied().unwrap_or(0)
    }

    pub(crate) fn dithers(&self) -> bool {
        self.dithers
    }

    pub(crate) fn fading(&self) -> impl Iterator<Item = u32> + '_ {
        self.pick.fades.keys().chain(self.fades.keys()).copied()
    }

    pub(crate) fn fade_piece(&mut self, id: u32, fade: u8) {
        if !self.pick.fades.contains_key(&id) {
            self.fades.entry(id).or_insert(fade);
        }
    }

    pub(crate) fn hide(&mut self, id: u32) {
        if !self.pick.hidden.contains(&id) {
            self.hidden.insert(id);
        }
    }

    pub(crate) fn hides(&self, id: u32) -> bool {
        self.pick.hidden.contains(&id) || self.hidden.contains(&id)
    }

    pub(crate) fn hidden(&self) -> impl Iterator<Item = u32> + '_ {
        self.pick.hidden.iter().chain(&self.hidden).copied()
    }
}

fn levels(groups: &Groups, eye: &Eye) -> BTreeMap<u32, usize> {
    let mut levels = BTreeMap::new();
    for group in groups.iter() {
        let (level, fade) = group.shown(eye);
        for level in [fade.and_then(|(to, _)| to), level].into_iter().flatten() {
            let shown = group.renderers_of(Some(level)).iter();
            levels.extend(shown.map(|&r| (r, level)));
        }
    }
    levels
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lens {
    Perspective { half_tan: f32 },
    Orthographic { half_height: f32 },
}

impl Lens {
    pub(crate) fn new(fov: f32, projection: Projection) -> Self {
        match projection {
            Projection::Orthographic { size } => Self::Orthographic { half_height: size },
            Projection::Perspective => Self::Perspective {
                half_tan: (fov.to_radians() * 0.5).tan(),
            },
        }
    }

    pub(crate) fn of(cam: &Camera) -> Self {
        Self::new(cam.fov, cam.projection)
    }

    pub(crate) fn relative_height(self, size: f32, distance: f32) -> f32 {
        match self {
            Self::Orthographic { half_height } => size / (2.0 * half_height),
            Self::Perspective { half_tan } => match distance * half_tan {
                d if d > 0.0 => size / (2.0 * d),
                _ => f32::INFINITY,
            },
        }
    }
}

pub(crate) fn screen_height(size: f32, eye: Vec3, lens: Lens, world: Mat4) -> f32 {
    let distance = world.w_axis.truncate().distance(eye);
    lens.relative_height(size, distance)
}

pub(crate) fn max_scale(world: Mat4) -> f32 {
    let axes = [world.x_axis, world.y_axis, world.z_axis];
    axes.iter()
        .map(|a| a.truncate().length())
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod fade_gpu;
#[cfg(test)]
mod fade_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod lens_tests;
#[cfg(test)]
mod tests;
