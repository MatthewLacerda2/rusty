//! What the renderer reads of an open world: which stand-ins it has, and which show. It is
//! read, never written, so nothing the sim computes depends on a stand-in.

use std::collections::BTreeSet;
use std::sync::Arc;

use rusty_core::paths;

use super::{Streaming, WorldManifest};
use crate::Scene;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandInFile {
    /// The piece's scene, as a load names it.
    pub piece: String,
    /// The [`StandIn`](super::StandIn) beside it.
    pub path: String,
}

pub(super) fn files(world: &WorldManifest, at: impl Fn(&str) -> String) -> Arc<[StandInFile]> {
    let pieces = world.pieces.iter();
    let baked = pieces.filter_map(|p| Some((&p.scene, p.stand_in.as_ref()?)));
    baked
        .map(|(piece, path)| StandInFile {
            piece: at(piece),
            path: at(path),
        })
        .collect()
}

impl Streaming {
    /// The open world's, in the manifest's order. One list an opening: `Arc::ptr_eq` tells
    /// two openings of one world apart.
    pub fn stand_ins(&self) -> Option<&Arc<[StandInFile]>> {
        self.world.as_ref().map(|world| &world.stand_ins)
    }

    /// For each of [`stand_ins`](Self::stand_ins), whether its piece is not in the World,
    /// whoever loaded it. None shows before the base is in.
    pub fn stand_ins_shown(scene: &Scene) -> Vec<bool> {
        let Some(world) = scene.loads.streaming.world.as_ref() else {
            return Vec::new();
        };
        let handles = scene.loaded.handles().into_iter();
        let held: BTreeSet<String> = handles
            .filter_map(|h| scene.loaded.path_of(h).map(paths::stored))
            .collect();
        let files = world.stand_ins.iter();
        files
            .map(|f| !world.opening && !held.contains(&f.piece))
            .collect()
    }
}
