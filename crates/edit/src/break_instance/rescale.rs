//! A Scale Factor change on a whole placed by reference: no model instance rebuilds its pieces'
//! offsets, so they follow the meshes.

use std::collections::BTreeSet;
use std::path::Path;

use glam::Vec3;

use crate::prefab::diff::masked;
use crate::prefab::live::shift_baseline;
use rusty_asset::breaks::{break_sets, BreakSet};
use rusty_asset::{AssetRef, ModelNode};
use rusty_scene::Scene;

/// `(piece, extent)` of each piece of `path` still under its whole, taken before the re-import.
/// `skip` holds the parts a model instance rebuilds, offsets and all.
pub(crate) fn piece_extents(scene: &Scene, path: &str, skip: &BTreeSet<u32>) -> Vec<(u32, f32)> {
    let Ok(asset) = rusty_asset::imported(Path::new(path)) else {
        return Vec::new();
    };
    let nodes = asset.node_tree();
    let sets = break_sets(&nodes).sets;
    if sets.is_empty() {
        return Vec::new();
    }
    let sub_of = |id: u32| {
        let mesh = scene.world.mesh(id)?;
        let reference = AssetRef::parse(mesh.asset_ref.as_deref()?).ok()?;
        (reference.path == path).then_some(reference.sub_object)
    };
    let held = |&id: &u32| {
        let (sub, parent) = (sub_of(id)?, scene.world.parent_id(id)?);
        let drawn: Vec<String> = match scene.world.lod_group(parent) {
            Some(group) => {
                let renderers = group.levels.iter().flat_map(|l| &l.renderers);
                renderers.filter_map(|&r| sub_of(r)).collect()
            }
            None => sub_of(parent).into_iter().collect(),
        };
        let is_set = |set: &BreakSet| {
            holds(&nodes, &set.pieces, &sub) && drawn.iter().any(|d| holds(&nodes, &set.whole, d))
        };
        sets.iter().any(is_set).then_some((id, extent(scene, id)?))
    };
    let ids = scene.world.ids_with_mesh().into_iter();
    ids.filter(|id| !skip.contains(id))
        .filter_map(|id| held(&id))
        .collect()
}

pub(crate) fn rescale_pieces(scene: &mut Scene, before: &[(u32, f32)]) {
    let mut moved = false;
    for &(id, was) in before {
        let Some(ratio) = extent(scene, id).map(|now| now / was) else {
            continue;
        };
        if !ratio.is_finite() || ratio <= 0.0 || ratio == 1.0 {
            continue;
        }
        let linked = scene.world.prefab_link(id).is_some();
        let doc = linked.then(|| scene.world.reference_document(id)).flatten();
        if let Some(mut t) = scene.world.transform_mut(id) {
            t.position *= ratio;
            moved = true;
        }
        if let Some(doc) = doc {
            shift_baseline(&mut scene.world, id, &masked(&doc));
        }
    }
    if moved {
        scene.update_all_colliders();
    }
}

fn holds(nodes: &[ModelNode], set: &[usize], sub: &str) -> bool {
    set.iter().any(|&i| nodes[i].mesh.as_deref() == Some(sub))
}

fn extent(scene: &Scene, id: u32) -> Option<f32> {
    let mesh = scene.world.mesh(id)?;
    let points = mesh.vertices.iter().map(|v| Vec3::from_array(v.position));
    let (lo, hi) = points.fold(None, |b: Option<(Vec3, Vec3)>, p| {
        Some(b.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))))
    })?;
    Some((hi - lo).max_element())
}
