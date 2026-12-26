use crate::gpu::ops::{remade, KeptList};
use std::collections::BTreeSet;
use std::sync::Arc;

use glam::Vec3;

use rusty_core::collections::Map;
use rusty_scene::lighting::occlusion::gather::Fingerprints;
use rusty_scene::lighting::occlusion::{OcclusionData, SceneOcclusion};
use rusty_scene::revision::Revision;
use rusty_scene::Scene;

/// One loaded scene's PVS, bound to that scene's members alone.
#[derive(Default)]
pub(crate) struct ScenePvs {
    handle: u32,
    data: Option<Arc<OcclusionData>>,
    seen: Option<Revision>,
    stale: bool,
    touched: BTreeSet<u32>,
    prints: Fingerprints,
    unchanged: Map<u32, u32>,
    changed: BTreeSet<u32>,
    broken: BTreeSet<u32>,
    silent: BTreeSet<u32>,
    layers: u32,
    reported: Option<(Revision, bool)>,
    /// The floating origin's offset last refreshed at: the bake's cells are authored.
    origin: (glam::IVec3, Vec3),
    pub(super) rechecked: usize,
}

#[cfg(test)]
pub(crate) type BindingState = (bool, u32, Vec<(u32, u32)>, Vec<u32>);

impl ScenePvs {
    pub(super) fn of(handle: u32) -> Self {
        Self {
            handle,
            ..Self::default()
        }
    }

    pub(super) fn handle(&self) -> u32 {
        self.handle
    }

    pub(super) fn stale(&self) -> Option<crate::StaleOcclusion> {
        self.data.as_ref()?;
        let (changed, occluders) = (self.changed.len(), self.broken.len());
        let stale = crate::StaleOcclusion { changed, occluders };
        (changed > 0).then_some(stale)
    }

    pub(super) fn holds_data(&self) -> bool {
        self.data.is_some()
    }

    pub(super) fn forget(&mut self) {
        self.stale = true;
    }

    pub(super) fn touch(&mut self, id: u32) {
        self.touched.insert(id);
    }

    pub(super) fn regroup(&mut self, scene: &Scene) {
        if self.prints.regroup(scene) {
            self.stale = true;
        }
    }

    pub(super) fn refresh(&mut self, scene: &Scene, pvs: &SceneOcclusion) {
        self.rechecked = 0;
        let origin = &scene.loaded.origin;
        if origin.steps() != self.origin.0 {
            // The shift moved every static: their prints, in authored space, held.
            self.origin = (origin.steps(), origin.offset_f32());
            self.touched.clear();
        }
        let revision = pvs.revision();
        if self.stale || self.seen != Some(revision) {
            remade(KeptList::Occlusion);
            self.bind(scene, pvs);
        } else if !self.touched.is_empty() {
            let touched = std::mem::take(&mut self.touched);
            touched.into_iter().for_each(|id| self.check(scene, id));
        } else {
            return;
        }
        self.warn_changed(revision);
    }

    fn bind(&mut self, scene: &Scene, pvs: &SceneOcclusion) {
        (self.seen, self.stale) = (Some(pvs.revision()), false);
        self.touched.clear();
        self.data = pvs.as_ref().map(Arc::clone);
        self.unchanged.clear();
        self.changed.clear();
        self.broken.clear();
        self.silent.clear();
        self.layers = 0;
        let Some(data) = self.data.clone() else {
            return;
        };
        self.prints.regroup(scene);
        self.prints.sweep();
        for baked in &data.objects {
            self.check(scene, baked.entity);
        }
    }

    fn check(&mut self, scene: &Scene, id: u32) {
        let Some(data) = self.data.as_deref() else {
            return;
        };
        let Some(i) = data.object_of(id) else {
            return;
        };
        let baked = data.objects[i as usize];
        self.rechecked += 1;
        // Another scene's object under a baked id (or one gone to `DontDestroyOnLoad`) is not
        // the baked one: this PVS never hides it.
        let mine = scene.member_of_handle(id, self.handle);
        let now = mine.then(|| self.prints.of(scene, id)).flatten();
        let now = now.map(|(print, _)| print);
        if now == Some(baked.fingerprint) {
            self.unchanged.insert(id, i);
            self.changed.remove(&id);
            self.broken.remove(&id);
            if baked.occluder {
                self.layers |= 1u32 << scene.world.layer(id).min(31);
                match casts(scene, id) {
                    true => self.silent.remove(&id),
                    false => self.silent.insert(id),
                };
            }
        } else {
            self.unchanged.remove(&id);
            self.changed.insert(id);
            self.silent.remove(&id);
            if baked.occluder {
                self.broken.insert(id);
            }
        }
    }

    fn warn_changed(&mut self, revision: Revision) {
        let (moved, broken) = (self.changed.len(), self.broken.len());
        if !warning_due(self.reported, revision, (moved, broken)) {
            return;
        }
        self.reported = Some((revision, broken > 0));
        log::warn!(
            "[Occlusion] the bake is older than the scene's statics: {moved} baked mesh(es) \
             changed since; {}. Generate Lighting or Bake Occlusion re-bakes it.",
            match broken {
                0 => "they are always drawn".to_string(),
                n => format!("{n} were occluders, so nothing is occlusion-culled"),
            }
        );
    }

    fn usable(&self) -> bool {
        self.broken.is_empty()
    }

    pub(super) fn row(&self, eye: Vec3, mask: u32) -> Option<u32> {
        let data = self.data.as_deref().filter(|_| self.usable())?;
        (mask & self.layers == self.layers)
            .then(|| data.row_at(eye + self.origin.1))
            .flatten()
    }

    pub(super) fn shadow_row(&self, light: Vec3) -> Option<u32> {
        let data = self.data.as_deref().filter(|_| self.usable())?;
        let light = light + self.origin.1;
        self.silent.is_empty().then(|| data.row_at(light)).flatten()
    }

    pub(super) fn occludes(&self, id: u32) -> bool {
        let Some(data) = self.data.as_deref() else {
            return false;
        };
        let at = self.unchanged.get(&id);
        at.is_some_and(|&i| data.objects[i as usize].occluder)
    }

    pub(super) fn cell_at(&self, eye: Vec3) -> Option<(Vec3, Vec3)> {
        let data = self.data.as_deref().filter(|_| self.usable())?;
        let back = |(lo, hi): (Vec3, Vec3)| (lo - self.origin.1, hi - self.origin.1);
        let cell = data.grid.index_of(eye + self.origin.1);
        cell.map(|cell| back(data.grid.bounds(cell)))
    }

    pub(super) fn hides(&self, row: u32, id: u32) -> bool {
        let Some(data) = self.data.as_deref() else {
            return false;
        };
        self.unchanged.get(&id).is_some_and(|&i| !data.sees(row, i))
    }

    #[cfg(test)]
    pub(super) fn state(&self) -> BindingState {
        let mut unchanged: Vec<_> = self.unchanged.iter().map(|(&e, &i)| (e, i)).collect();
        unchanged.sort_unstable();
        let usable = self.data.is_some() && self.usable();
        // A broken bake's layers are never read.
        let silent = self.silent.iter().copied().collect();
        (
            usable,
            if usable { self.layers } else { 0 },
            unchanged,
            silent,
        )
    }
}

fn casts(scene: &Scene, id: u32) -> bool {
    let mesh = scene.world.mesh(id);
    mesh.is_some_and(|m| m.cast_shadows.casts())
}

fn warning_due(
    reported: Option<(Revision, bool)>,
    revision: Revision,
    (moved, broken): (usize, usize),
) -> bool {
    let said = match reported {
        Some((r, said_broken)) if r == revision => broken == 0 || said_broken,
        _ => false,
    };
    moved > 0 && !said
}

#[cfg(test)]
#[path = "warn_tests.rs"]
mod warn_tests;
