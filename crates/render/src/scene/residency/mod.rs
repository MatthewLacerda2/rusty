use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::MeshHandle;
use crate::{MeshId, Renderer};
use rusty_asset::MapRef;
use rusty_scene::{Scene, SceneId};

#[derive(Default)]
pub(crate) struct Residency {
    main: Option<(SceneId, bool)>,
    held: Option<SceneId>,
    particles: BTreeMap<SceneId, BTreeSet<MeshHandle>>,
    /// Meshes resident without clusters because the pool was full.
    pub(crate) refused: BTreeSet<MeshId>,
    warmed: Vec<maps::Warmed>,
    maps: BTreeMap<SceneId, BTreeSet<MapRef>>,
    lightmaps: BTreeMap<SceneId, Vec<[Vec<String>; 3]>>,
    notes: notes::Gate,
    /// The loaded set's unload count last seen: an additive scene's unload keeps the
    /// scene's identity, so what only it used is released when the count moves.
    unloads: u64,
    /// An unload seen whose members may still be in the World (their destroys run a tick
    /// later from `OnDestroy` or the command channel): released once they have left.
    waiting: bool,
}

impl Residency {
    fn drew(&mut self, id: SceneId, playing: bool) -> Option<SceneId> {
        let last = self.main.replace((id, playing));
        match (last, playing) {
            (_, false) => self.held = None,
            (Some((was, false)), true) => self.held = Some(was),
            _ => {}
        }
        let left = last.map(|(was, _)| was).filter(|&was| was != id)?;
        Some(left)
    }

    /// `settled` is asked only while an unload waits, so a frame with none costs a compare.
    fn unloaded(&mut self, unloads: u64, settled: impl FnOnce() -> bool) -> bool {
        self.waiting |= std::mem::replace(&mut self.unloads, unloads) != unloads;
        if !self.waiting || !settled() {
            return false;
        }
        self.waiting = false;
        true
    }

    fn enters_play(&self, scene: &Scene) -> bool {
        scene.is_playing() && self.main == Some((scene.id(), false))
    }

    pub(crate) fn changes_level(&self, scene: &Scene) -> bool {
        scene.is_playing() && (self.main).is_some_and(|(id, played)| played && id != scene.id())
    }

    /// The next frame's end releases again.
    pub(crate) fn ask_release(&mut self) {
        self.waiting = true;
    }

    pub(crate) fn warmed(&mut self, token: &Arc<()>, id: MeshId) {
        self.warmup(token).meshes.insert(id);
    }

    fn warmup(&mut self, token: &Arc<()>) -> &mut maps::Warmed {
        let at = (self.warmed.iter()).position(|w| w.token.as_ptr() == Arc::as_ptr(token));
        let at = at.unwrap_or_else(|| {
            self.warmed.push(maps::Warmed::new(token));
            self.warmed.len() - 1
        });
        &mut self.warmed[at]
    }

    fn warming(&mut self) -> &[maps::Warmed] {
        self.warmed.retain(|w| w.token.strong_count() > 0);
        &self.warmed
    }

    pub(super) fn forget(&mut self, id: SceneId) {
        self.particles.remove(&id);
        self.maps.remove(&id);
        self.lightmaps.remove(&id);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Released {
    pub meshes: u32,
    pub clustered: bool,
}

impl Renderer {
    pub(crate) fn note_particle_mesh(&mut self, id: SceneId, handle: MeshHandle) {
        let residency = &mut self.retained.residency;
        residency.particles.entry(id).or_default().insert(handle);
    }

    /// Residency settles before the frame's counters, so they read what is left resident.
    pub(crate) fn finish_main_frame(
        &mut self,
        view: &crate::RenderView,
        scene: &Scene,
        (bias, editor_mode): (f32, bool),
    ) {
        self.settle_residency(scene);
        self.lap("release");
        let budget = self.texture_budget_mb(editor_mode);
        self.stream_mips(scene, view.scene_size().height, (bias, budget));
        self.finish_counters(view);
        self.note_video_memory(scene, budget);
    }

    fn settle_residency(&mut self, scene: &Scene) {
        if self.is_aside() {
            return;
        }
        if self.retained.residency.enters_play(scene) {
            self.note_held_maps(scene);
        }
        let residency = &mut self.retained.residency;
        let unloaded = residency.unloaded(scene.loaded.unloads(), || scene.unload_settled());
        match residency.drew(scene.id(), scene.is_playing()) {
            Some(left) if residency.held != Some(left) => self.forget_scene(left),
            Some(_) => {}
            None if unloaded => {}
            None => return,
        }
        self.retained.spare_targets.clear();
        let released = self.release_unused_meshes();
        if released.clustered {
            self.retry_refused(scene);
        }
        self.release_unused_textures(scene);
        self.release_unused_lightmaps();
    }

    pub(super) fn forget_scene(&mut self, id: SceneId) {
        if self.retained.drop_scene(id) {
            self.materials.release_scene(id);
        }
        self.retained.residency.forget(id);
        self.stand_ins.forget_scene(id);
    }

    pub(crate) fn release_unused_meshes(&mut self) -> Released {
        let retained = &mut self.retained;
        let objects = retained.scenes.iter().flat_map(|(_, s)| s.objects.values());
        let particles = retained.residency.particles.values().flatten();
        let used: BTreeSet<MeshHandle> = objects
            .map(|o| o.mesh)
            .chain(particles.copied())
            .chain(self.stand_ins.ghost_meshes())
            .collect();
        let mut used: BTreeSet<MeshId> = (used.into_iter())
            .map(|h| retained.meshes.id(h).clone())
            .collect();
        let warming = retained.residency.warming().iter();
        used.extend(warming.flat_map(|w| &w.meshes).cloned());
        let gone: Vec<MeshId> = (self.gpu_meshes.keys())
            .filter(|id| !used.contains(id))
            .cloned()
            .collect();
        let mut released = Released::default();
        for id in gone {
            let mesh = self.gpu_meshes.remove(&id).expect("listed above");
            released.meshes += 1;
            released.clustered |= mesh.clusters.is_some();
            self.retained.residency.refused.remove(&id);
        }
        released
    }

    fn retry_refused(&mut self, scene: &Scene) {
        let residency = &self.retained.residency;
        if residency.refused.is_empty() {
            return;
        }
        let Some(rs) = self.retained.scene(scene.id()) else {
            return;
        };
        let mut sources: BTreeMap<MeshId, u32> = BTreeMap::new();
        for (&entity, object) in &rs.objects {
            let id = self.retained.meshes.id(object.mesh);
            if residency.refused.contains(id) {
                sources.entry(id.clone()).or_insert(entity);
            }
        }
        for (id, entity) in sources {
            let Some(mesh) = scene.world.mesh(entity) else {
                continue;
            };
            let resident = self.gpu_meshes.get(&id).map(|g| g.revision);
            if resident == Some(mesh.revision) {
                self.attach_clusters(&id, (mesh.clusters(), &mesh.indices));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Residency;
    use rusty_scene::SceneId;

    #[test]
    fn a_new_identity_leaves_the_last_and_play_holds_the_edit_scene() {
        let (a, b, c) = (SceneId::next(), SceneId::next(), SceneId::next());
        let mut r = Residency::default();
        assert_eq!(r.drew(a, false), None, "the first frame leaves nothing");
        assert_eq!(r.drew(a, true), None, "Play keeps the identity");
        assert_eq!(r.held, Some(a), "Play on a drawn edit scene holds it");
        assert_eq!(r.drew(b, true), Some(a), "a play-mode load leaves it");
        assert_eq!(r.held, Some(a), "but it stays held");
        assert_eq!(r.drew(c, true), Some(b));
        assert_eq!(r.drew(a, false), Some(c), "Stop puts the edit scene back");
        assert_eq!(r.held, None, "and holds nothing more");
    }

    #[test]
    fn a_play_entry_whose_first_tick_loaded_a_scene_holds_the_edit_scene() {
        let (edit, level) = (SceneId::next(), SceneId::next());
        let mut r = Residency::default();
        r.drew(edit, false);
        assert_eq!(r.drew(level, true), Some(edit), "Start() loaded a level");
        assert_eq!(r.held, Some(edit), "Stop goes back to the edit scene");
    }

    #[test]
    fn an_unload_is_seen_once_per_count() {
        let mut r = Residency::default();
        assert!(!r.unloaded(0, || true), "nothing unloaded yet");
        assert!(r.unloaded(1, || true), "an additive scene went");
        assert!(!r.unloaded(1, || true), "and is released once");
        assert!(
            r.unloaded(0, || true),
            "a Stop's fresh set moves the count too"
        );
    }

    #[test]
    fn an_unload_waits_until_its_members_have_left() {
        let mut r = Residency::default();
        assert!(!r.unloaded(1, || false), "its destroys run a tick later");
        assert!(!r.unloaded(1, || false), "still there");
        assert!(r.unloaded(1, || true), "gone: released now");
        assert!(
            !r.unloaded(1, || unreachable!()),
            "nothing waits: not asked"
        );
    }

    #[test]
    fn a_game_playing_from_its_first_frame_holds_nothing() {
        let (a, b) = (SceneId::next(), SceneId::next());
        let mut r = Residency::default();
        assert_eq!(r.drew(a, true), None);
        assert_eq!(r.drew(b, true), Some(a));
        assert_eq!(r.held, None, "a player build's first level is not held");
    }
}

mod maps;
pub(crate) use maps::scene_maps;
pub(crate) mod notes;

#[cfg(test)]
mod gpu_tests;

#[cfg(test)]
mod edges_gpu_tests;

#[cfg(test)]
mod maps_gpu_tests;

#[cfg(test)]
mod holders_gpu_tests;

#[cfg(test)]
mod held_gpu_tests;

#[cfg(test)]
mod notes_gpu_tests;
