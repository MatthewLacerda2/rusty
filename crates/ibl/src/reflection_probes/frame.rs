use std::borrow::Cow;
use std::collections::HashSet;

use glam::Vec3;

use super::{ProbeArray, Shown, SPARE_SLOTS};
use crate::cubemap::{read_cube_shape, CubeShape, Refusal};
use crate::realtime::{is_key, RealtimeProbes};
use crate::upload::load;
use crate::IblGpu;
use rusty_scene::ReflectionProbe;

/// What a frame places: the probes the renderer may bind, and their scene's settings.
pub struct Placement<'a> {
    pub probes: Cow<'a, [ReflectionProbe]>,
    /// Texels, of a realtime probe with none of its own.
    pub resolution: u32,
    /// Bytes.
    pub budget: u64,
    pub eye: Vec3,
}

impl ProbeArray {
    /// Whether the array was made again, so a bind group over it is stale.
    pub fn update(&mut self, gpu: IblGpu, realtime: &mut RealtimeProbes, at: Placement) -> bool {
        let probes = realtime.stand_in(at.probes, at.resolution);
        let (mut rebuilt, mut settled) = (false, false);
        // Each failing pass refuses one more cube, so this ends.
        while !settled {
            let (made, placed) = self.place_probes(gpu, realtime, &probes, (at.eye, at.budget));
            (rebuilt, settled) = (rebuilt | made, placed);
        }
        rebuilt
    }

    fn place_probes(
        &mut self,
        gpu: IblGpu,
        realtime: &mut RealtimeProbes,
        probes: &[ReflectionProbe],
        (eye, budget): (Vec3, u64),
    ) -> (bool, bool) {
        let (mut wanted, reserve) = self.want(realtime, probes, eye, budget);
        // The fallback must be slot 0: the shader reads its flag there.
        wanted.sort_by_key(|&(i, _)| (!probes[i].fallback, i));
        let wanted: Vec<_> = wanted.into_iter().map(|(i, s)| (&probes[i], s)).collect();
        let held = &*realtime;
        let shows = |path: &str| !is_key(path) || held.ready(path);
        let fades = |path: &str| held.fading(path);
        let shown: Shown = (&shows, &fades);
        let device = (gpu.device, gpu.writes.0);
        let (copies, rebuilt) = self.place(device, (&wanted, &reserve), shown, budget);
        (rebuilt, self.copy_cubes(gpu, realtime, copies))
    }

    fn want(
        &mut self,
        realtime: &mut RealtimeProbes,
        probes: &[ReflectionProbe],
        camera_pos: Vec3,
        budget: u64,
    ) -> (Vec<(usize, CubeShape)>, Held) {
        let format = self.format;
        let mut wanted: Vec<(usize, CubeShape)> = Vec::new();
        let mut reserve: Held = Vec::new();
        let cap = self.cap;
        let (mut face, mut paths) = (0, HashSet::<Cow<str>>::new());
        for i in ranked(probes, camera_pos) {
            if wanted.len() == cap {
                break;
            }
            let path = probes[i].cubemap_path.as_str();
            let exempt = wanted.iter().all(|&(j, _)| probes[j].fallback);
            let mut back = realtime.back_of(path);
            // Room for one: update over it.
            if let Some((_, shape)) = &back {
                let pair = array_bytes(face.max(shape.size), paths.len() + 2 + SPARE_SLOTS, format);
                if paths.len() + 2 > cap || (!exempt && pair > budget) {
                    back = None;
                }
                realtime.pair(path, back.is_some());
            }
            let cubes: Vec<Cow<str>> = std::iter::once(Cow::Borrowed(path))
                .chain(back.iter().map(|(k, _)| Cow::Owned(k.clone())))
                .filter(|c| !paths.contains(c))
                .collect();
            if paths.len() + cubes.len() > cap {
                continue;
            }
            let held = paths.len() + cubes.len() + SPARE_SLOTS;
            // No budget until a non-fallback probe is in, so a far fallback never evicts it.
            let over = |size: u32| !exempt && array_bytes(face.max(size), held, format) > budget;
            if over(0) {
                continue;
            }
            if let Some(shape) = realtime.shape(path) {
                self.know(path, shape);
            }
            let Some(shape) = self.shape(path) else {
                continue;
            };
            if over(shape.size) {
                continue;
            }
            face = face.max(shape.size);
            paths.extend(cubes);
            reserve.extend(back);
            wanted.push((i, shape));
        }
        (wanted, reserve)
    }

    fn copy_cubes(
        &mut self,
        gpu: IblGpu,
        realtime: &mut RealtimeProbes,
        copies: Vec<super::CubeCopy>,
    ) -> bool {
        let (mut loaded, mut placed) = (Vec::new(), true);
        for (path, shape, slot, shift) in copies {
            if is_key(&path) {
                realtime.lost(&path);
                continue;
            }
            self.loads += 1;
            match load(gpu, &path, (shape, self.format)) {
                Ok(cube) => loaded.push((cube, slot, shift)),
                Err(why) => {
                    self.refuse(&path, why);
                    placed = false;
                }
            }
        }
        self.fill(gpu.device, gpu.writes.0, &loaded);
        placed
    }
}

impl ProbeArray {
    pub(super) fn shape(&mut self, path: &str) -> Option<CubeShape> {
        if let Some(&known) = self.shapes.get(path) {
            return known;
        }
        match read_cube_shape(path) {
            Ok(shape) if Self::admits(path, shape.size) => {
                self.shapes.insert(path.to_string(), Some(shape));
                Some(shape)
            }
            Ok(_) => {
                self.shapes.insert(path.to_string(), None);
                None
            }
            Err(why) => {
                self.refuse(path, why);
                None
            }
        }
    }

    fn refuse(&mut self, path: &str, why: Refusal) {
        log::warn!("[Reflection] cubemap {path} is left out: {why}");
        self.table.forget(|p| p == path);
        self.shapes.insert(path.to_string(), None);
    }
}

/// Realtime back cubes.
type Held = Vec<(String, CubeShape)>;

/// Bytes: six faces of `format` blocks, a third more for the mips.
pub(crate) fn array_bytes(face: u32, cubes: usize, format: wgpu::TextureFormat) -> u64 {
    let (edge, _) = format.block_dimensions();
    let block = u64::from(format.block_copy_size(None).unwrap_or(8));
    let blocks = u64::from(face.div_ceil(edge));
    let level = blocks * blocks * block * 6;
    level * 4 / 3 * cubes as u64
}

pub(super) fn ranked(probes: &[ReflectionProbe], camera_pos: Vec3) -> Vec<usize> {
    let mut order: Vec<usize> = (0..probes.len())
        .filter(|&i| !probes[i].cubemap_path.is_empty())
        .collect();
    let distance = |i: usize| probes[i].volume_distance_sq(camera_pos);
    order.sort_by(|&a, &b| {
        (!probes[a].fallback)
            .cmp(&!probes[b].fallback)
            .then(distance(a).total_cmp(&distance(b)))
            .then(a.cmp(&b))
    });
    order
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod frame_tests;

#[cfg(test)]
#[path = "cap_tests.rs"]
mod cap_tests;

#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;

#[cfg(test)]
#[path = "format_tests.rs"]
mod format_tests;

#[cfg(test)]
#[path = "refuse_tests.rs"]
mod refuse_tests;

#[cfg(test)]
#[path = "fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
#[path = "pick_tests.rs"]
mod pick_tests;
