//! What a game does to a streamed world: open, source, ranges, loaded, close.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use rusty_core::paths;

use super::shown::{files, StandInFile};
use super::WorldManifest;
use crate::runtime::loads::LoadMode;
use crate::Scene;

/// Play only: Stop and another `"Single"` load close it.
#[derive(Debug, Default)]
pub struct Streaming {
    pub(super) world: Option<OpenWorld>,
}

/// Pieces are manifest indices, in ordered maps.
#[derive(Debug)]
pub(super) struct OpenWorld {
    pub(super) manifest: WorldManifest,
    pub(super) base: String,
    pub(super) paths: Vec<String>,
    pub(super) stand_ins: Arc<[StandInFile]>,
    /// Waiting for the base.
    pub(super) opening: bool,
    pub(super) source: Option<u32>,
    /// `(load, unload)`, unset streams nothing.
    pub(super) ranges: Option<(f32, f32)>,
    pub(super) loaded: BTreeMap<usize, u32>,
    pub(super) pending: BTreeMap<usize, u32>,
    /// Not retried until out of range.
    pub(super) failed: BTreeSet<usize>,
}

const NOT_OPEN: &str = "no world is open: open one first";

impl Streaming {
    /// Queues the base `"Single"`.
    pub fn open(scene: &mut Scene, project: &Path, manifest: &str) -> Result<(), String> {
        if !scene.is_playing() {
            return Err("the world streamer runs only in Play".to_string());
        }
        if scene.loads.streaming.world.is_some() {
            return Err("a world is already open: close it first".to_string());
        }
        let world = WorldManifest::load(project, manifest)?;
        let folder = Path::new(manifest).parent().unwrap_or(Path::new(""));
        let at = |file: &str| paths::stored(&paths::to_slash(&project.join(folder).join(file)));
        let base = at(&world.base);
        let pieces = world.pieces.iter().map(|p| at(&p.scene)).collect();
        let stand_ins = files(&world, at);
        scene.loads.request_in(base.clone(), LoadMode::Single);
        scene.loads.streaming.world = Some(OpenWorld {
            manifest: world,
            base,
            paths: pieces,
            stand_ins,
            opening: true,
            source: None,
            ranges: None,
            loaded: BTreeMap::new(),
            pending: BTreeMap::new(),
            failed: BTreeSet::new(),
        });
        Ok(())
    }

    pub fn set_source(scene: &mut Scene, id: u32) -> Result<(), String> {
        let exists = scene.world.contains(id);
        let world = scene.loads.streaming.world.as_mut().ok_or(NOT_OPEN)?;
        if !exists {
            return Err(format!("no entity {id} to stream around"));
        }
        world.source = Some(id);
        Ok(())
    }

    /// Metres from a piece's box.
    pub fn set_range(scene: &mut Scene, load: f32, unload: f32) -> Result<(), String> {
        let world = scene.loads.streaming.world.as_mut().ok_or(NOT_OPEN)?;
        if load.is_nan() || unload.is_nan() || load < 0.0 || unload < 0.0 {
            return Err(format!(
                "ranges must be numbers of 0 or more, not {load} and {unload}"
            ));
        }
        if unload <= load {
            return Err(format!(
                "the unload range ({unload}) must be greater than the load range ({load})"
            ));
        }
        world.ranges = Some((load, unload));
        Ok(())
    }

    pub fn loaded(scene: &Scene) -> Result<Vec<String>, String> {
        let world = scene.loads.streaming.world.as_ref().ok_or(NOT_OPEN)?;
        // `pending` holds a piece that activated since the last step.
        let mut paths: Vec<String> = world
            .loaded
            .keys()
            .chain(world.pending.keys())
            .map(|&i| &world.paths[i])
            .filter(|path| scene.loaded.handle_of(path).is_some())
            .cloned()
            .collect();
        paths.sort();
        Ok(paths)
    }

    /// By handle, one activated this step included.
    pub fn pieces(scene: &Scene) -> BTreeSet<u32> {
        let Some(world) = scene.loads.streaming.world.as_ref() else {
            return BTreeSet::new();
        };
        let joined = world.loaded.keys().chain(world.pending.keys());
        joined
            .filter_map(|&i| scene.loaded.handle_of(&world.paths[i]))
            .collect()
    }

    /// The base and other scenes stay. An unload returns the active path.
    pub fn close(scene: &mut Scene) -> Result<Option<Option<String>>, String> {
        let mut world = scene.loads.streaming.world.take().ok_or(NOT_OPEN)?;
        // A piece may have activated since the last step.
        world.settle(scene);
        for &op in world.pending.values() {
            scene.loads.cancel(op);
        }
        let mut active = None;
        for (&piece, &handle) in &world.loaded {
            if scene.loaded.path_of(handle) == Some(world.paths[piece].as_str()) {
                active = super::tick::unload(scene, handle).or(active);
            }
        }
        Ok(active)
    }

    pub fn is_open(&self) -> bool {
        self.world.is_some()
    }

    pub fn source(&self) -> Option<u32> {
        self.world.as_ref()?.source
    }

    /// In the World's space.
    pub fn source_position(scene: &Scene) -> Option<Vec3> {
        scene.loads.streaming.world.as_ref()?.source_at(scene)
    }

    pub(crate) fn forget(&mut self, id: u32) {
        if let Some(world) = self.world.as_mut() {
            world.source = world.source.filter(|&s| s != id);
        }
    }
}
