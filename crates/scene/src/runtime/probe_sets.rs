//! A loaded scene's own bakes: the active scene's are `Scene::probes`,
//! `Scene::reflection_probes`, `Scene::occlusion` and `Scene::sound_paths`; the others wait on
//! their entries, moved, never cloned, so a set keeps its revision.

use std::borrow::Cow;

use glam::{Vec3, Vec4};

use crate::lighting::occlusion::SceneOcclusion;
use crate::lighting::probe::{ProbeField, ProbeVolume};
use crate::lighting::reflection_probe::{ReflectionProbe, ReflectionProbeSet};
use crate::lighting::sh::Sh9;
use crate::runtime::membership::Member;
use crate::Scene;

#[derive(Clone, Debug, Default)]
pub struct SceneBakes {
    pub light: ProbeVolume,
    pub reflection: ReflectionProbeSet,
    pub pvs: SceneOcclusion,
    pub sound: crate::sound_paths::SceneSoundPaths,
}

impl Scene {
    fn own_handle(&self) -> u32 {
        self.active_handle().unwrap_or_default()
    }

    pub fn in_active_scene(&self, id: u32) -> bool {
        self.member_of(id) == Some(Member::Scene(self.active_handle()))
    }

    pub fn probe_sets(&self) -> Vec<(u32, &ProbeVolume)> {
        self.in_load_order(&self.probes, |p| &p.light)
    }

    pub fn with_probe_field<R>(&self, f: impl FnOnce(ProbeField<'_>) -> R) -> R {
        let sets = self.probe_sets();
        f(ProbeField::new(&sets).shifted(self.loaded.origin.offset_f32()))
    }

    pub fn sample_probes(&self, position: Vec3) -> Option<Sh9> {
        match self.loaded.scenes.is_empty() {
            true => self
                .probes
                .sample(position + self.loaded.origin.offset_f32()),
            false => self.with_probe_field(|f| f.sample(position)),
        }
    }

    pub fn sample_probe_occlusion(&self, position: Vec3) -> Option<Vec4> {
        match self.loaded.scenes.is_empty() {
            true => (self.probes).sample_occlusion(position + self.loaded.origin.offset_f32()),
            false => self.with_probe_field(|f| f.sample_occlusion(position)),
        }
    }

    /// By handle, in load order; 0 is the World's one scene.
    pub fn pvs_sets(&self) -> Vec<(u32, &SceneOcclusion)> {
        self.in_load_order(&self.occlusion, |p| &p.pvs)
    }

    pub fn member_of_handle(&self, id: u32, handle: u32) -> bool {
        match self.member_of(id) {
            Some(Member::Scene(Some(h))) => h == handle,
            Some(Member::Scene(None)) => handle == self.own_handle(),
            Some(Member::DontDestroyOnLoad) | None => false,
        }
    }

    pub fn probes_empty(&self) -> bool {
        self.probe_sets().iter().all(|(_, v)| v.is_empty())
    }

    pub fn all_reflection_probes(&self) -> Vec<&ReflectionProbe> {
        let sets = self.in_load_order(&self.reflection_probes, |p| &p.reflection);
        sets.into_iter().flat_map(|(_, s)| &s.probes).collect()
    }

    /// Where the active scene's reflection probes start in `reflection_candidates`.
    pub fn own_reflection_offset(&self) -> usize {
        let handle = self.own_handle();
        let sets = self.in_load_order(&self.reflection_probes, |p| &p.reflection);
        let before = sets.iter().take_while(|(h, _)| *h != handle);
        before.map(|(_, s)| s.probes.len()).sum()
    }

    /// Every loaded scene's probes with one fallback, the active scene's (Unity's environment
    /// reflection); another's is an ordinary probe.
    pub fn reflection_candidates(&self) -> Cow<'_, [ReflectionProbe]> {
        let own = &self.reflection_probes.probes;
        let handle = self.own_handle();
        let sets = self.in_load_order(&self.reflection_probes, |p| &p.reflection);
        if sets
            .iter()
            .all(|(h, s)| *h == handle || s.probes.is_empty())
        {
            return Cow::Borrowed(own);
        }
        let probe = |h: u32, p: &ReflectionProbe| ReflectionProbe {
            fallback: p.fallback && h == handle,
            ..p.clone()
        };
        let each = sets
            .into_iter()
            .flat_map(|(h, s)| s.probes.iter().map(move |p| (h, p)));
        Cow::Owned(each.map(|(h, p)| probe(h, p)).collect())
    }

    pub(crate) fn in_load_order<'a, T>(
        &'a self,
        own: &'a T,
        of: impl Fn(&'a SceneBakes) -> &'a T,
    ) -> Vec<(u32, &'a T)> {
        let handle = self.own_handle();
        let others = self.loaded.scenes.iter().filter(|s| s.handle != handle);
        let parked = others.filter_map(|s| Some((s.handle, of(s.parked.as_ref()?))));
        let mut sets: Vec<(u32, &T)> = parked.collect();
        let at = sets.partition_point(|(h, _)| *h < handle);
        sets.insert(at, (handle, own));
        sets
    }

    /// The World's while it is active, else its parked ones.
    pub fn probes_of(&self, handle: u32) -> Option<(&ProbeVolume, &ReflectionProbeSet)> {
        if handle == self.own_handle() {
            return Some((&self.probes, &self.reflection_probes));
        }
        let entry = self.loaded.scenes.iter().find(|s| s.handle == handle)?;
        let parked = entry.parked.as_ref()?;
        Some((&parked.light, &parked.reflection))
    }

    pub fn pvs_of(&self, handle: u32) -> Option<&SceneOcclusion> {
        if handle == self.own_handle() {
            return Some(&self.occlusion);
        }
        let entry = self.loaded.scenes.iter().find(|s| s.handle == handle)?;
        Some(&entry.parked.as_ref()?.pvs)
    }

    pub fn sound_paths_of(&self, handle: u32) -> Option<&rusty_acoustics::SoundPaths> {
        let mut sets = self.sound_paths_sets().into_iter();
        sets.find(|(h, _)| *h == handle)?.1.as_deref()
    }

    pub fn park_bakes(&mut self, handle: u32, probes: SceneBakes) {
        if let Some(entry) = self.loaded.entry(handle) {
            entry.parked = Some(probes);
        }
    }

    pub(super) fn swap_probes(&mut self, old: u32, new: u32) {
        let held = SceneBakes {
            light: std::mem::take(&mut self.probes),
            reflection: std::mem::take(&mut self.reflection_probes),
            pvs: std::mem::take(&mut self.occlusion),
            sound: std::mem::take(&mut self.sound_paths),
        };
        if let Some(entry) = self.loaded.entry(old) {
            entry.parked = Some(held);
        }
        let next = self.loaded.entry(new).and_then(|e| e.parked.take());
        let next = next.unwrap_or_default();
        self.probes = next.light;
        self.reflection_probes = next.reflection;
        self.occlusion = next.pvs;
        self.sound_paths = next.sound;
    }
}

#[cfg(test)]
#[path = "probe_sets_tests.rs"]
mod tests;
