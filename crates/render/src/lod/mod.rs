use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use rusty_components::{LodFade, LodGroupComponent, LodShown, Projection};
use rusty_core::collections::Set;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};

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
    hidden: Set<u32>,
    /// Each shown renderer's level, filled only under `LodLevel`.
    levels: BTreeMap<u32, usize>,
    fades: BTreeMap<u32, u8>,
    dithers: bool,
}

impl LodSelection {
    #[cfg(test)]
    pub(crate) fn for_camera(scene: &Scene, cam: &Camera) -> Self {
        Self::for_view(scene, cam, ViewMode::SHADED, true)
    }

    /// A capture passes no `fades`: nothing smooths the pattern out of a cubemap.
    pub(crate) fn for_view(scene: &Scene, cam: &Camera, mode: ViewMode, fades: bool) -> Self {
        let track = mode == ViewMode::LOD_LEVEL;
        let lens = Lens::of(cam);
        let picked = Self::build(scene, track, |group, world| {
            let height = screen_height(group.size * max_scale(world), cam.position, lens, world);
            match fades {
                true => group.shown_at(height),
                false => LodShown {
                    level: group.level_at(height),
                    fade: None,
                },
            }
        });
        Self {
            dithers: fades,
            ..picked
        }
    }

    pub(crate) fn finest(scene: &Scene) -> Self {
        Self::build(scene, false, |_, _| LodShown {
            level: Some(0),
            fade: None,
        })
    }

    /// The level a renderer shows, `None` for a mesh in no LOD Group or outside `LodLevel`.
    pub(crate) fn level(&self, id: u32) -> Option<usize> {
        self.levels.get(&id).copied()
    }

    pub(crate) fn levelled(&self) -> impl Iterator<Item = u32> + '_ {
        self.levels.keys().copied()
    }

    /// 0 for one drawn whole.
    pub(crate) fn fade(&self, id: u32) -> u8 {
        self.fades.get(&id).copied().unwrap_or(0)
    }

    pub(crate) fn dithers(&self) -> bool {
        self.dithers
    }

    pub(crate) fn fading(&self) -> impl Iterator<Item = u32> + '_ {
        self.fades.keys().copied()
    }

    pub(crate) fn fade_piece(&mut self, id: u32, fade: u8) {
        self.fades.entry(id).or_insert(fade);
    }

    pub(crate) fn hide(&mut self, id: u32) {
        self.hidden.insert(id);
    }

    pub(crate) fn hides(&self, id: u32) -> bool {
        !self.hidden.is_empty() && self.hidden.contains(&id)
    }

    pub(crate) fn hidden(&self) -> impl Iterator<Item = u32> + '_ {
        self.hidden.iter().copied()
    }

    fn build(
        scene: &Scene,
        track: bool,
        pick: impl Fn(&LodGroupComponent, Mat4) -> LodShown,
    ) -> Self {
        let groups = scene.world.ids_with_lod_group();
        let mut hidden = Set::with_capacity_and_hasher(groups.len() * 2, Default::default());
        let (mut levels, mut fades) = (BTreeMap::new(), BTreeMap::new());
        for id in groups {
            if !scene.world.is_active_in_hierarchy(id) {
                continue;
            }
            let Some(group) = scene.world.lod_group(id) else {
                continue;
            };
            let (level, fade) = drawn(pick(&group, scene.world.local_to_world(id)));
            let of = |level: Option<usize>| -> &[u32] {
                let level = level.and_then(|i| group.levels.get(i));
                level.map_or(&[], |l| &l.renderers)
            };
            let (out, into) = (of(level), of(fade.and_then(|(to, _)| to)));
            let keep = |r: &u32| out.contains(r) || into.contains(r);
            hidden.extend(group.renderers().filter(|r| !keep(r)));
            if let Some((to, steps)) = fade {
                // One both levels list is drawn whole.
                let parts = |of: &[u32], other: &[u32], fade: u8| -> Vec<(u32, u8)> {
                    let alone = of.iter().filter(|r| !other.contains(r));
                    alone.map(|&r| (r, fade)).collect()
                };
                fades.extend(parts(out, into, steps));
                fades.extend(parts(into, out, steps | FADE_IN));
                if let (true, Some(to)) = (track, to) {
                    levels.extend(into.iter().map(|&r| (r, to)));
                }
            }
            if let (true, Some(level)) = (track, level) {
                levels.extend(out.iter().map(|&r| (r, level)));
            }
        }
        Self {
            hidden,
            levels,
            fades,
            dithers: false,
        }
    }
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
