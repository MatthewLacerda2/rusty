use std::path::{Path, PathBuf};

use glam::Vec3;

use rusty_render::ibl::reflection_bake::{cube_file, BakedCube, CUBE_PREFIX};
use rusty_scene::lighting::reflection_probe::clamp_resolution;
use rusty_scene::lighting::sh::Sh9;
use rusty_scene::{ReflectionProbe, ReflectionProbeSet, Scene};

pub(super) struct ReflectionSnapshot {
    probes: Vec<(ReflectionProbe, u32)>,
}

// What a cube is baked from: a change to any, or to the count, stales the staged cubes.
type BakeInputs = (Vec3, u32, f32, f32, bool, bool);

impl ReflectionSnapshot {
    pub(super) fn take(scene: &Scene) -> Self {
        let default = scene.lighting_settings.reflections.resolution;
        Self::of(&scene.reflection_probes, default)
    }

    pub(super) fn of(set: &ReflectionProbeSet, default: u32) -> Self {
        let probes = set.probes.iter();
        let probes = probes
            .map(|p| (p.clone(), clamp_resolution(p.resolution.unwrap_or(default))))
            .collect();
        Self { probes }
    }

    pub(super) fn len(&self) -> usize {
        self.probes.len()
    }

    pub(super) fn get(&self, i: usize) -> Option<&(ReflectionProbe, u32)> {
        self.probes.get(i)
    }

    pub(super) fn changed(&self, scene: &Scene) -> bool {
        let now = Self::take(scene);
        now.probes.len() != self.probes.len()
            || now
                .probes
                .iter()
                .zip(&self.probes)
                .any(|(a, b)| inputs(a) != inputs(b))
    }
}

fn inputs((p, resolution): &(ReflectionProbe, u32)) -> BakeInputs {
    (
        p.position,
        *resolution,
        p.near_clip,
        p.far_clip,
        p.shadows,
        p.manual,
    )
}

#[derive(Default)]
pub(super) struct StagedCubemaps {
    files: Vec<(PathBuf, PathBuf)>,
    // A failed commit resumes at this file.
    moved: usize,
    irradiance: Vec<Sh9>,
    /// By probe index: its staged file, `None` for a realtime probe.
    order: Vec<Option<usize>>,
    dir: Option<PathBuf>,
}

impl StagedCubemaps {
    pub(super) fn len(&self) -> usize {
        self.order.len()
    }

    pub(super) fn skip(&mut self, dir: &Path) {
        self.dir = Some(dir.to_path_buf());
        self.order.push(None);
    }

    pub(super) fn write(&mut self, dir: &Path, baked: &BakedCube) -> Result<(), String> {
        let bytes = &baked.bytes;
        self.dir = Some(dir.to_path_buf());
        let target = cube_file(dir, self.order.len());
        let mut staged = target.clone().into_os_string();
        staged.push(".baking");
        let staged = PathBuf::from(staged);
        // lint: allow(asset-write) a `.baking` staging file no cache reads; `commit` notes the cube it moves into place
        std::fs::write(&staged, bytes).map_err(|e| {
            format!(
                "Failed to write reflection cubemap {}: {e}",
                staged.display()
            )
        })?;
        self.order.push(Some(self.files.len()));
        self.files.push((staged, target));
        self.irradiance.push(baked.irradiance);
        Ok(())
    }

    pub(super) fn commit(&mut self, set: &mut ReflectionProbeSet) -> Result<(), String> {
        while let Some((staged, target)) = self.files.get(self.moved) {
            let path = target.to_string_lossy().into_owned();
            // Noted before the rename, so the editor never reads its own write as an outside edit.
            rusty_core::fs::written::note_written(&path);
            // lint: allow(atomic-write) publishes a cube staged whole beside its name at bake time
            std::fs::rename(staged, target)
                .map_err(|e| format!("Failed to write reflection cubemap {path}: {e}"))?;
            self.moved += 1;
        }
        for (i, at) in self.order.iter().enumerate() {
            let Some(&at) = at.as_ref() else {
                self.keep_or_drop(set, i);
                continue;
            };
            set.set_cubemap(i, self.files[at].1.to_string_lossy().into_owned());
            set.set_irradiance(i, Some(self.irradiance[at]));
        }
        Ok(())
    }

    /// A realtime probe keeps its cube, unless placement moved it off the index owning that file.
    fn keep_or_drop(&self, set: &mut ReflectionProbeSet, i: usize) {
        let (Some(dir), Some(p)) = (&self.dir, set.probes.get(i)) else {
            return;
        };
        let path = Path::new(&p.cubemap_path);
        let named = path.file_name().and_then(|n| n.to_str());
        let a_cube = named.is_some_and(|n| n.starts_with(CUBE_PREFIX) && n.ends_with(".ktx2"));
        if a_cube && path.parent() == Some(dir.as_path()) && path != cube_file(dir, i) {
            set.set_cubemap(i, String::new());
        }
    }
}

impl Drop for StagedCubemaps {
    fn drop(&mut self) {
        for (staged, _) in &self.files[self.moved..] {
            let _ = std::fs::remove_file(staged);
        }
    }
}
