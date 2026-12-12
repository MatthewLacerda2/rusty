//! Unity's `GameObject.scene`, as a membership: the World stays one. Only roots are tagged;
//! a child is its root's scene, an untagged root the active one's (so a spawn joins it), and a
//! change of active scene first tags every untagged root with the old one.

use std::collections::BTreeMap;

use crate::Scene;

pub const DONT_DESTROY_ON_LOAD: &str = "DontDestroyOnLoad";

#[derive(Clone, Debug)]
pub(super) struct Loaded {
    pub(super) handle: u32,
    path: Option<String>,
    settings: Option<SceneSettings>,
    file: file::SceneFile,
    pub(super) parked: Option<super::probe_sets::SceneBakes>,
}

/// Empty: the World's one scene. Otherwise in load order, the `"Single"` one first.
#[derive(Clone, Debug, Default)]
pub struct LoadedScenes {
    /// `DontDestroyOnLoad`'s roots, until destroyed or Stop.
    pub persistent: std::collections::BTreeSet<u32>,
    pub(super) scenes: Vec<Loaded>,
    pub(super) active: u32,
    next: u32,
    roots: BTreeMap<u32, u32>,
    unloads: u64,
    leaving: Vec<u32>,
    pub origin: super::origin::FloatingOrigin,
    pub prints: crate::lighting::occlusion::Rebased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    DontDestroyOnLoad,
    Scene(Option<u32>),
}

impl LoadedScenes {
    pub fn paths(&self, active: Option<&str>) -> Vec<Option<String>> {
        match self.scenes.is_empty() {
            true => vec![active.map(str::to_string)],
            false => self.scenes.iter().map(|s| s.path.clone()).collect(),
        }
    }

    pub fn path_of(&self, handle: u32) -> Option<&str> {
        let scene = self.scenes.iter().find(|s| s.handle == handle)?;
        scene.path.as_deref()
    }

    pub fn handle_of(&self, path: &str) -> Option<u32> {
        let found = self.scenes.iter().find(|s| s.path.as_deref() == Some(path));
        found.map(|s| s.handle)
    }

    /// Moves on each unload, for the renderer.
    pub fn unloads(&self) -> u64 {
        self.unloads
    }

    pub fn tag(&mut self, root: u32, handle: u32) {
        self.roots.insert(root, handle);
    }

    pub(crate) fn forget(&mut self, root: u32) {
        self.roots.remove(&root);
    }

    pub fn tag_of(&self, root: u32) -> Option<u32> {
        self.roots.get(&root).copied()
    }

    pub(super) fn entry(&mut self, handle: u32) -> Option<&mut Loaded> {
        self.scenes.iter_mut().find(|s| s.handle == handle)
    }

    pub fn handles(&self) -> Vec<u32> {
        self.scenes.iter().map(|s| s.handle).collect()
    }

    pub fn file(&self, handle: u32) -> Option<&file::SceneFile> {
        let scene = self.scenes.iter().find(|s| s.handle == handle)?;
        Some(&scene.file)
    }

    pub fn kept_settings(&self, handle: u32) -> Option<&SceneSettings> {
        let scene = self.scenes.iter().find(|s| s.handle == handle)?;
        scene.settings.as_ref()
    }

    pub fn active(&self) -> u32 {
        self.active
    }

    /// One left too.
    pub fn active_of_set(&self) -> Option<u32> {
        (!self.scenes.is_empty()).then_some(self.active)
    }

    pub fn several(&self) -> bool {
        self.scenes.len() > 1
    }

    pub fn rename(&mut self, handle: u32, path: &str) {
        if let Some(entry) = self.entry(handle) {
            entry.path = Some(path.to_string());
        }
    }
}

impl LoadedScenes {
    pub(crate) fn shape(&self) -> impl serde::Serialize + '_ {
        let scenes = self.scenes.iter();
        let scenes: Vec<_> = scenes.map(|s| (s.handle, &s.path, &s.settings)).collect();
        (scenes, self.active, &self.roots, &self.persistent)
    }
}

impl Scene {
    pub fn member_of(&self, id: u32) -> Option<Member> {
        if !self.world.contains(id) {
            return None;
        }
        let line = || std::iter::once(id).chain(self.world.ancestors(id));
        if line().any(|a| self.loaded.persistent.contains(&a)) {
            return Some(Member::DontDestroyOnLoad);
        }
        let root = line().last().unwrap_or(id);
        let loaded = &self.loaded;
        let handle = match loaded.scenes.is_empty() {
            true => None,
            false => Some(loaded.roots.get(&root).copied().unwrap_or(loaded.active)),
        };
        Some(Member::Scene(handle))
    }

    pub(crate) fn keep_membership(&mut self, id: u32, before: Option<Member>) {
        if self.world.parent_id(id).is_some() {
            self.keep_dropped_tag(id, before);
        }
        let loaded = &mut self.loaded;
        if self.world.parent_id(id).is_some() {
            loaded.roots.remove(&id);
            loaded.persistent.remove(&id);
            return;
        }
        match before {
            Some(Member::DontDestroyOnLoad) => {
                loaded.persistent.insert(id);
            }
            Some(Member::Scene(Some(handle))) => {
                loaded.roots.insert(id, handle);
            }
            Some(Member::Scene(None)) | None => {}
        }
    }

    pub fn member_path(&self, id: u32, active: Option<&str>) -> Option<String> {
        match self.member_of(id)? {
            Member::DontDestroyOnLoad => Some(DONT_DESTROY_ON_LOAD.to_string()),
            Member::Scene(None) => active.map(str::to_string),
            Member::Scene(Some(handle)) => self.loaded.path_of(handle).map(str::to_string),
        }
    }

    pub fn reset_loaded(&mut self) {
        self.loaded = LoadedScenes {
            persistent: std::mem::take(&mut self.loaded.persistent),
            unloads: self.loaded.unloads,
            origin: self.loaded.origin,
            ..Default::default()
        };
    }

    /// A `"Single"` load: survivors stay persistent; the focus stays if it is one.
    pub fn reset_loaded_keeping(&mut self, survivors: &std::collections::BTreeSet<u32>) {
        self.loaded.persistent.retain(|id| survivors.contains(id));
        let focus = &mut self.loaded.origin.focus;
        *focus = focus.filter(|id| survivors.contains(id));
        self.reset_loaded();
    }

    pub fn open_loaded(&mut self, base: Option<String>) {
        if !self.loaded.scenes.is_empty() {
            return;
        }
        let file = self.file_of_world();
        let loaded = &mut self.loaded;
        loaded.scenes.push(Loaded {
            handle: FIRST_SCENE,
            path: base,
            settings: None,
            file,
            parked: None,
        });
        loaded.active = FIRST_SCENE;
        loaded.next = FIRST_SCENE + 1;
    }

    /// `base` names the World's scene on its first additive load.
    pub fn join_loaded(
        &mut self,
        base: Option<String>,
        path: String,
        settings: SceneSettings,
        roots: &[u32],
        file: file::SceneFile,
    ) -> u32 {
        self.open_loaded(base);
        let loaded = &mut self.loaded;
        let handle = loaded.next;
        loaded.next += 1;
        loaded.scenes.push(Loaded {
            handle,
            path: Some(path),
            settings: Some(settings),
            file,
            parked: Some(Default::default()),
        });
        for &root in roots {
            loaded.roots.insert(root, handle);
        }
        handle
    }

    pub fn active_handle(&self) -> Option<u32> {
        (!self.loaded.scenes.is_empty()).then_some(self.loaded.active)
    }

    /// Unity's `SetActiveScene`.
    pub fn set_active_scene(&mut self, handle: u32) -> Option<String> {
        self.loaded.entry(handle)?;
        if handle != self.loaded.active {
            self.freeze_roots();
            let held = Some(self.settings());
            let old = self.loaded.active;
            if let Some(entry) = self.loaded.entry(old) {
                entry.settings = held;
            }
            let next = self.loaded.entry(handle).and_then(|e| e.settings.take());
            if let Some(settings) = next {
                self.put_settings(settings);
            }
            self.swap_probes(old, handle);
            self.loaded.active = handle;
        }
        Some(self.loaded.path_of(handle).unwrap_or_default().to_string())
    }

    pub(super) fn roots_where(&self, keep: impl Fn(Member) -> bool) -> Vec<u32> {
        let roots = self.world.ids().iter().copied();
        let roots = roots.filter(|&id| self.world.parent_id(id).is_none());
        let kept = roots.filter(|&id| self.member_of(id).is_some_and(&keep));
        kept.collect()
    }

    pub(super) fn freeze_roots(&mut self) {
        let active = self.loaded.active;
        let untagged = self.roots_where(|m| m == Member::Scene(Some(active)));
        for id in untagged {
            self.loaded.roots.entry(id).or_insert(active);
        }
    }
}

pub const FIRST_SCENE: u32 = 0;

pub mod authoring;
pub mod file;
mod settings;
mod unload;

pub use settings::SceneSettings;

#[cfg(test)]
mod authoring_tests;
#[cfg(test)]
mod tests;
