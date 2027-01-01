use std::path::PathBuf;
use std::sync::Arc;

use rusty_acoustics::{decode, encode, SoundPaths};

use crate::io::Saved;
use crate::Scene;

const SUFFIX: &str = ".soundpaths";

pub fn path_of(scene_path: &str) -> PathBuf {
    PathBuf::from(format!("{scene_path}{SUFFIX}"))
}

pub fn save(scene: &Scene, scene_path: &str) -> Result<Saved, String> {
    save_of(scene, scene_path, scene.sound_paths.as_deref())
}

/// `paths` in place of the active scene's: one of several loaded scenes' own.
pub fn save_of(
    scene: &Scene,
    scene_path: &str,
    paths: Option<&SoundPaths>,
) -> Result<Saved, String> {
    let want = paths.map(encode);
    let files = &scene.disk_text.bakes;
    files.store(&path_of(scene_path), want.as_deref(), "Audio")
}

/// Read from the file alone, so a load can read it before it touches the live scene.
pub struct SoundPathsFile {
    path: PathBuf,
    read: std::io::Result<Option<Vec<u8>>>,
}

pub fn read(scene_path: &str) -> SoundPathsFile {
    let path = path_of(scene_path);
    let read = match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    SoundPathsFile { path, read }
}

pub fn apply(scene: &mut Scene, file: SoundPathsFile) {
    let SoundPathsFile { path, read } = file;
    scene.sound_paths = None;
    let bytes = match read {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return scene.disk_text.bakes.loaded(&path, None, None),
        Err(e) => {
            log::warn!(
                "[Audio] could not read {} ({e}): the scene has no sound paths, and the file is \
                 kept",
                path.display()
            );
            return scene.disk_text.bakes.unreadable(&path, &e.to_string());
        }
    };
    match decode(&bytes) {
        Ok(paths) => {
            scene
                .disk_text
                .bakes
                .loaded(&path, Some(&bytes), Some(&bytes));
            scene.sound_paths = Some(Arc::new(paths));
        }
        Err(why) => {
            log::warn!(
                "[Audio] {} refused ({why}): the scene has no sound paths until \
                 Audio.BakePaths(), and the next save removes the file",
                path.display()
            );
            scene.disk_text.bakes.refused(&path, &bytes, &why);
        }
    }
}

pub fn load(scene: &mut Scene, scene_path: &str) {
    apply(scene, read(scene_path));
}

impl Scene {
    /// The next save writes what lands here even over a newer file another process baked.
    pub fn put_baked_sound_paths(&mut self, paths: Option<SoundPaths>) {
        self.disk_text.bakes.baked(SUFFIX);
        self.sound_paths = paths.map(Arc::new);
    }
}
