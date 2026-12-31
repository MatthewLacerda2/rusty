use crate::serialize::{apply_world_data, to_scene_data};
use rusty_scene::serialize::SceneData;
use rusty_scene::Scene;

pub struct SceneSnapshot {
    data: SceneData,
    probes: rusty_scene::lighting::probe::ProbeVolume,
    decals: rusty_scene::decal::DecalSet,
    /// The document apply clears the inspected probe.
    inspected_reflection_probe: Option<usize>,
    /// The id Play began with (a Play `Scene.Load` replaces it): a pending bake matches on it.
    id: rusty_scene::SceneId,
    /// Kept so the engine's next write at the scene file is not taken for an outside change.
    disk_text: rusty_scene::io::DiskText,
    // No document field holds these three: each is a bake's own file beside the scene.
    occlusion: Option<std::sync::Arc<rusty_scene::lighting::occlusion::OcclusionData>>,
    navmesh: rusty_scene::nav_settings::SavedNavmesh,
    sound_paths: rusty_scene::sound_paths::SceneSoundPaths,
    /// A Play load records its own bake sidecars; Stop drops them with this.
    bake_files: rusty_scene::io::BakeFiles,
    /// The scene files edit mode had loaded, and which entity belongs to which.
    loaded: rusty_scene::runtime::membership::LoadedScenes,
    /// Whole, each loaded scene's part with it: the document keeps only what one file saves.
    lightmaps: rusty_scene::lighting::lightmap_set::LightmapSet,
}

impl SceneSnapshot {
    pub fn capture(scene: &Scene) -> Self {
        Self {
            data: to_scene_data(scene),
            probes: scene.probes.clone(),
            decals: scene.decals.clone(),
            inspected_reflection_probe: scene.inspected_reflection_probe,
            id: scene.id(),
            disk_text: scene.disk_text(),
            occlusion: (*scene.occlusion).clone(),
            navmesh: scene.navmesh.clone(),
            sound_paths: scene.sound_paths.clone(),
            bake_files: scene.bake_files().clone(),
            loaded: scene.loaded.clone(),
            lightmaps: (*scene.lightmaps).clone(),
        }
    }

    pub fn restore(self, scene: &mut Scene) {
        apply_world_data(scene, self.data);
        scene.decals.restore(self.decals);
        scene.inspected_reflection_probe = self.inspected_reflection_probe;
        scene.probes = self.probes;
        scene.restore_id(self.id);
        scene.restore_disk_text(self.disk_text);
        if *scene.occlusion != self.occlusion {
            *scene.occlusion = self.occlusion;
        }
        scene.navmesh = self.navmesh;
        scene.sound_paths = self.sound_paths;
        scene.restore_bake_files(self.bake_files);
        scene.loaded = self.loaded;
        scene.lightmaps = self.lightmaps.into();
    }
}

#[cfg(all(test, feature = "dev"))]
mod camera_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod lightmap_tests;
#[cfg(test)]
mod linked_tests;
#[cfg(test)]
mod tests;
