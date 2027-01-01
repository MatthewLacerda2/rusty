use rusty_scene::lighting::io::{read_lighting_sidecar, LightingFile};
use rusty_scene::nav_settings::{read_navmesh, NavmeshFile};
use rusty_scene::serialize::{RehydratedScene, SceneData};
use rusty_scene::sound_paths::SoundPathsFile;
use rusty_scene::Scene;

pub use crate::serialize::staged;

pub struct SceneSidecars {
    pub(super) navmesh: NavmeshFile,
    pub(super) lighting: LightingFile,
    pub(super) sound: SoundPathsFile,
}

impl SceneSidecars {
    pub fn read(path: &str) -> Self {
        Self {
            navmesh: read_navmesh(path),
            lighting: read_lighting_sidecar(path),
            sound: rusty_scene::sound_paths::read(path),
        }
    }

    pub fn saved_navmesh(&self) -> Option<std::sync::Arc<[u8]>> {
        self.navmesh.bytes()
    }
}

/// Read from the files alone, never a live scene: `Scene.LoadAsync` prepares it on its own thread.
pub struct PreparedScene {
    pub(super) path: String,
    pub(super) document: RehydratedScene,
    pub(super) sidecars: SceneSidecars,
    pub(super) baked_navmesh: Option<Vec<u8>>,
    /// `document` staged, for the swap to adopt.
    pub(super) staged: Option<Box<Scene>>,
}

impl PreparedScene {
    pub fn new(path: String, document: RehydratedScene, sidecars: SceneSidecars) -> Self {
        Self {
            path,
            document,
            sidecars,
            baked_navmesh: None,
            staged: None,
        }
    }

    /// Test hook: only tests reach it, through `super::swap_in` and the root package's GPU tests.
    pub fn from_data(data: SceneData, path: &str) -> Self {
        let document = RehydratedScene::new(data);
        Self::new(path.to_string(), document, SceneSidecars::read(path))
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn data(&self) -> &SceneData {
        self.document.data()
    }

    /// Does the swap's work on the entities now, on the calling thread.
    pub fn stage(&mut self) -> &mut Scene {
        let document = &self.document;
        let staged = (self.staged).get_or_insert_with(|| Box::new(staged(document.clone())));
        staged
    }

    pub fn set_baked_navmesh(&mut self, bytes: Vec<u8>) {
        self.baked_navmesh = Some(bytes);
    }

    pub fn take_baked_navmesh(&mut self) -> Option<Vec<u8>> {
        self.baked_navmesh.take()
    }
}
