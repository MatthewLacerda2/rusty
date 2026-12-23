//! The streamer's `FixedUpdate` step, fed by sim state alone so a replay matches.

use std::collections::BTreeSet;

use glam::Vec3;
use rusty_core::paths;

use super::streamer::OpenWorld;
use super::Streaming;
use crate::runtime::loads::{LoadMode, LoadStatus};
use crate::Scene;

impl Streaming {
    /// An unload returns the active path.
    pub fn tick(scene: &mut Scene) -> Option<Option<String>> {
        let mut world = scene.loads.streaming.world.take()?;
        if world.opening && !scene.loads.is_pending(&world.base) {
            log::warn!(
                "[Scene] streaming: the base {} did not load, so the world is closed",
                world.base
            );
            return None;
        }
        let mut active = None;
        if !world.opening {
            world.settle(scene);
            active = world.stream(scene);
        }
        scene.loads.streaming.world = Some(world);
        active
    }

    /// True until the next tick.
    pub fn activated(scene: &Scene) -> bool {
        scene.loads.streaming.world.as_ref().is_some_and(|world| {
            let done = |&op: &u32| scene.loads.status(op) == Some(LoadStatus::Done);
            world.pending.values().any(done)
        })
    }

    /// Only the open world's base keeps the streamer.
    pub fn on_single_load(scene: &mut Scene, path: &str, survivors: &BTreeSet<u32>) {
        let Some(mut world) = scene.loads.streaming.world.take() else {
            return;
        };
        if world.opening && world.base == path {
            world.opening = false;
            world.source = world.source.filter(|id| survivors.contains(id));
            scene.loads.streaming.world = Some(world);
            return;
        }
        for &op in world.pending.values() {
            scene.loads.cancel(op);
        }
    }
}

/// `None`: the last scene stays.
pub(super) fn unload(scene: &mut Scene, handle: u32) -> Option<Option<String>> {
    match scene.unload_scene(handle) {
        Ok(active) => Some(active),
        Err(why) => {
            log::warn!("[Scene] streaming: a piece stays loaded: {why}");
            None
        }
    }
}

impl OpenWorld {
    pub(super) fn settle(&mut self, scene: &Scene) {
        let paths = &self.paths;
        let (loaded, failed) = (&mut self.loaded, &mut self.failed);
        self.pending.retain(|&piece, &mut op| {
            match scene.loads.status(op) {
                Some(LoadStatus::Loading | LoadStatus::Ready) => return true,
                Some(LoadStatus::Done) => {
                    if let Some(handle) = scene.loaded.handle_of(&paths[piece]) {
                        loaded.insert(piece, handle);
                    }
                }
                Some(LoadStatus::Failed) => {
                    failed.insert(piece);
                }
                Some(LoadStatus::Replaced) | None => {}
            }
            false
        });
        // A script unloaded it.
        loaded.retain(|&piece, &mut handle| {
            scene.loaded.path_of(handle) == Some(paths[piece].as_str())
        });
    }

    fn stream(&mut self, scene: &mut Scene) -> Option<Option<String>> {
        let (load, unload_at) = self.ranges?;
        let at = self.position(scene)?;
        let wanted = self.manifest.pieces_within(at, load);
        let keep = self.manifest.pieces_within(at, unload_at);
        self.pending.retain(|piece, &mut op| {
            let stays = keep.contains(piece);
            if !stays {
                scene.loads.cancel(op);
            }
            stays
        });
        self.failed.retain(|piece| keep.contains(piece));
        let mut active = None;
        let leaving: Vec<usize> = self
            .loaded
            .keys()
            .copied()
            .filter(|piece| !keep.contains(piece))
            .collect();
        for piece in leaving {
            if let Some(handle) = self.loaded.remove(&piece) {
                active = unload(scene, handle).or(active);
            }
        }
        self.request(scene, at, &wanted);
        active
    }

    /// Nearest first, ties by index. Others' loads are left alone.
    fn request(&mut self, scene: &mut Scene, at: Vec3, wanted: &BTreeSet<usize>) {
        let mut missing: Vec<(f32, usize)> = wanted
            .iter()
            .copied()
            .filter(|i| {
                !self.loaded.contains_key(i)
                    && !self.pending.contains_key(i)
                    && !self.failed.contains(i)
            })
            .map(|i| (self.manifest.pieces[i].distance_squared(at), i))
            .collect();
        if missing.is_empty() {
            return;
        }
        let handles = scene.loaded.handles().into_iter();
        let held: BTreeSet<String> = handles
            .filter_map(|h| scene.loaded.path_of(h).map(paths::stored))
            .collect();
        missing.retain(|&(_, i)| {
            !held.contains(&self.paths[i]) && !scene.loads.is_pending(&self.paths[i])
        });
        missing.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, piece) in missing {
            let path = self.paths[piece].clone();
            let op = scene.loads.request_async_in(path, LoadMode::Additive);
            self.pending.insert(piece, op);
        }
    }

    pub(super) fn source_at(&self, scene: &Scene) -> Option<Vec3> {
        let id = self.source.filter(|&id| scene.world.contains(id))?;
        Some(scene.world.world_position(id)).filter(|at| at.is_finite())
    }

    /// Authored space, as the boxes are.
    fn position(&self, scene: &Scene) -> Option<Vec3> {
        let at = self.source_at(scene)?.as_dvec3() + scene.loaded.origin.offset();
        Some(at.as_vec3()).filter(|p| p.is_finite())
    }
}
