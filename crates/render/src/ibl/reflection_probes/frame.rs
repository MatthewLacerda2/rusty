use std::borrow::Cow;
use std::collections::HashSet;

use glam::Vec3;

use super::{ProbeArray, Shown, SPARE_SLOTS};
use crate::ibl::cubemap::{read_cube_shape, CubeShape, Refusal};
use crate::ibl::realtime::is_key;
use crate::{RenderSwitch, Renderer};
use rusty_scene::{ReflectionProbe, Scene};

impl Renderer {
    pub(crate) fn update_reflection_probes(&mut self, scene: &Scene, camera_pos: Vec3) {
        // Each failing pass refuses one more cube, so this ends.
        while !self.place_reflection_probes(scene, camera_pos) {}
    }

    /// A bake capture reflects the sky alone, as Unity's one reflection bounce does: a cube
    /// it read would be the last bake's, so every bake would differ from the one before.
    /// Every loaded scene's probes (`Scene::reflection_candidates`), copies moved by a shift.
    pub(crate) fn bindable_probes<'a>(&self, scene: &'a Scene) -> Cow<'a, [ReflectionProbe]> {
        let on = self.switches.on(RenderSwitch::ReflectionProbes);
        if self.capture.static_only || !on {
            return Cow::Borrowed(&[]);
        }
        let listed = scene.reflection_candidates();
        let origin = &scene.loaded.origin;
        if origin.is_zero() {
            return listed;
        }
        let by = -origin.offset_f32();
        let moved = |p: &ReflectionProbe| ReflectionProbe {
            position: p.position + by,
            box_min: p.box_min + by,
            box_max: p.box_max + by,
            ..p.clone()
        };
        Cow::Owned(listed.iter().map(moved).collect())
    }

    fn place_reflection_probes(&mut self, scene: &Scene, camera_pos: Vec3) -> bool {
        let default = scene.lighting_settings.reflections.resolution;
        let probes = self.bindable_probes(scene);
        let probes = self.realtime_probes.stand_in(probes, default);
        let probes = &*probes;
        let budget = scene.lighting_settings.reflections.budget_bytes();
        let (mut wanted, reserve) = self.want_reflection_probes(probes, camera_pos, budget);
        // The fallback must be slot 0: the shader reads its flag there.
        wanted.sort_by_key(|&(i, _)| (!probes[i].fallback, i));
        let wanted: Vec<_> = wanted.into_iter().map(|(i, s)| (&probes[i], s)).collect();
        let realtime = &self.realtime_probes;
        let shows = |path: &str| !is_key(path) || realtime.ready(path);
        let fades = |path: &str| realtime.fading(path);
        let shown: Shown = (&shows, &fades);
        let (copies, rebuilt) = (self.reflection_probes).place(
            (&self.device, &self.queue),
            (&wanted, &reserve),
            shown,
            budget,
        );
        self.global_bind_group_dirty |= rebuilt;
        self.copy_reflection_cubes(copies)
    }

    fn want_reflection_probes(
        &mut self,
        probes: &[ReflectionProbe],
        camera_pos: Vec3,
        budget: u64,
    ) -> (Vec<(usize, CubeShape)>, Held) {
        let format = self.reflection_probes.format();
        let mut wanted: Vec<(usize, CubeShape)> = Vec::new();
        let mut reserve: Held = Vec::new();
        let cap = self.reflection_probes.cap;
        let (mut face, mut paths) = (0, HashSet::<Cow<str>>::new());
        for i in ranked(probes, camera_pos) {
            if wanted.len() == cap {
                break;
            }
            let path = probes[i].cubemap_path.as_str();
            let exempt = wanted.iter().all(|&(j, _)| probes[j].fallback);
            let mut back = self.realtime_probes.back_of(path);
            // Room for one: update over it.
            if let Some((_, shape)) = &back {
                let pair = array_bytes(face.max(shape.size), paths.len() + 2 + SPARE_SLOTS, format);
                if paths.len() + 2 > cap || (!exempt && pair > budget) {
                    back = None;
                }
                self.realtime_probes.pair(path, back.is_some());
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
            if let Some(shape) = self.realtime_probes.shape(path) {
                self.reflection_probes.know(path, shape);
            }
            let Some(shape) = self.reflection_probes.shape(path) else {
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

    fn copy_reflection_cubes(&mut self, copies: Vec<super::CubeCopy>) -> bool {
        let (mut loaded, mut placed) = (Vec::new(), true);
        for (path, shape, slot, shift) in copies {
            if is_key(&path) {
                self.realtime_probes.lost(&path);
                continue;
            }
            #[cfg(test)]
            {
                self.reflection_probes.loads += 1;
            }
            match self.load_cubemap_mips(&path, shape) {
                Ok(cube) => loaded.push((cube, slot, shift)),
                Err(why) => {
                    self.reflection_probes.refuse(&path, why);
                    placed = false;
                }
            }
        }
        (self.reflection_probes).fill(&self.device, &self.queue, &loaded);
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
