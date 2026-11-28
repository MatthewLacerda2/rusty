//! Each loaded scene's baked PVS, bound on its own (`pvs::ScenePvs`): a scene's PVS hides only
//! that scene's members, so loading or unloading a neighbour never makes it wrong or switches it
//! off, and a camera outside its grid culls nothing of that scene.

use glam::Vec3;

use rusty_scene::Scene;

mod pvs;
mod stale;

use pvs::ScenePvs;

#[cfg(test)]
pub(crate) use pvs::BindingState;

#[derive(Default)]
pub(crate) struct OcclusionBinding {
    /// In `Scene::pvs_sets` order.
    sets: Vec<ScenePvs>,
    /// Fingerprints the last refresh computed: a test hook (`camera_gpu_tests`).
    pub(crate) rechecked: usize,
}

/// The row of each bound PVS whose grid holds a point: few, as a point lies in few scenes' grids.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rows(Vec<(usize, u32)>);

impl OcclusionBinding {
    pub(super) fn forget(&mut self) {
        self.sets.iter_mut().for_each(ScenePvs::forget);
    }

    pub(super) fn touch(&mut self, id: u32) {
        let held = self.sets.iter_mut().filter(|s| s.holds_data());
        held.for_each(|s| s.touch(id));
    }

    pub(super) fn regroup(&mut self, scene: &Scene) {
        self.sets.iter_mut().for_each(|s| s.regroup(scene));
    }

    pub(super) fn refresh(&mut self, scene: &Scene) {
        let sets = scene.pvs_sets();
        self.sets
            .retain(|s| sets.iter().any(|(h, _)| *h == s.handle()));
        for (at, (handle, _)) in sets.iter().enumerate() {
            if self.sets.get(at).is_none_or(|s| s.handle() != *handle) {
                self.sets.insert(at, ScenePvs::of(*handle));
            }
        }
        self.rechecked = 0;
        for (binding, (_, pvs)) in self.sets.iter_mut().zip(&sets) {
            binding.refresh(scene, pvs);
            self.rechecked += binding.rechecked;
        }
    }

    fn rows(&self, at: impl Fn(&ScenePvs) -> Option<u32>) -> Option<Rows> {
        let each = self.sets.iter().enumerate();
        let rows: Vec<_> = each.filter_map(|(i, s)| Some((i, at(s)?))).collect();
        (!rows.is_empty()).then_some(Rows(rows))
    }

    pub(crate) fn row(&self, eye: Vec3, mask: u32) -> Option<Rows> {
        self.rows(|s| s.row(eye, mask))
    }

    pub(crate) fn shadow_row(&self, light: Vec3) -> Option<Rows> {
        self.rows(|s| s.shadow_row(light))
    }

    pub(crate) fn occludes(&self, id: u32) -> bool {
        self.sets.iter().any(|s| s.occludes(id))
    }

    /// The cell holding `eye` of each PVS in `rows`.
    pub(crate) fn cells_at<'a>(
        &'a self,
        rows: &'a Rows,
        eye: Vec3,
    ) -> impl Iterator<Item = (Vec3, Vec3)> + 'a {
        rows.0
            .iter()
            .filter_map(move |&(i, _)| self.sets[i].cell_at(eye))
    }

    pub(crate) fn hides(&self, rows: &Rows, id: u32) -> bool {
        rows.0.iter().any(|&(i, row)| self.sets[i].hides(row, id))
    }

    #[cfg(test)]
    pub(crate) fn bound(scene: &Scene) -> Self {
        let mut binding = Self::default();
        binding.refresh(scene);
        binding
    }

    #[cfg(test)]
    pub(crate) fn state(&self) -> Vec<(u32, BindingState)> {
        self.sets.iter().map(|s| (s.handle(), s.state())).collect()
    }
}

#[cfg(test)]
mod camera_gpu_tests;
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
pub(super) mod ops;
#[cfg(test)]
mod origin_tests;
#[cfg(test)]
mod pieces_tests;
#[cfg(test)]
mod shadow_tests;
