//! A whole model spawns every node, then each break piece moves under its whole, where it was
//! modelled.

use super::set_matrix;
use crate::break_instance::make_pieces;
use rusty_asset::breaks::break_sets;
use rusty_asset::model_node::worlds;
use rusty_asset::{Imported, ModelNode};
use rusty_scene::Scene;

/// `spawned[i]` is node `i`'s entity; a LOD level's parent is the set's group.
pub(super) fn finish(scene: &mut Scene, asset: &Imported, nodes: &[ModelNode], spawned: &[u32]) {
    let worlds = worlds(nodes);
    for set in break_sets(nodes).sets {
        let first = spawned[set.whole[0]];
        // The group sits where its first level in file order does, the set's first node here.
        let whole = match set.lod {
            true => scene.world.parent_id(first),
            false => Some(first),
        };
        // A whole named as another mesh's collider was not spawned with one.
        let drawn = |&w: &u32| match set.lod {
            true => scene.world.has_lod_group(w),
            false => scene.world.mesh(w).is_some(),
        };
        let Some(whole) = whole.filter(drawn) else {
            continue;
        };
        let from = worlds[set.whole[0]].inverse();
        let mut pieces = Vec::with_capacity(set.pieces.len());
        for &index in &set.pieces {
            let id = spawned[index];
            // A piece named as another mesh's collider was not spawned with one.
            if scene.world.mesh(id).is_none() || scene.set_parent(id, Some(whole)).is_err() {
                continue;
            }
            set_matrix(scene, id, from * worlds[index]);
            pieces.push((id, index));
        }
        make_pieces(scene, asset, nodes, whole, &pieces);
    }
}
