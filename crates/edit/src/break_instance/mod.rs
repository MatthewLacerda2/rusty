//! Each break piece hangs from its whole inactive, with a convex collider and a Rigidbody whose
//! mass is its share, by volume, of the default body's (`rusty_asset::breaks`); the whole gets a
//! `Breakable`.

mod rescale;

pub(crate) use rescale::{follow_scale, rescale_pieces};

use glam::{Mat3, Mat4, Vec3};

use crate::asset_instance::instantiate_sub;
use rusty_asset::breaks::{break_sets, volume, BreakSet};
use rusty_asset::model_node::worlds;
use rusty_asset::{Imported, ModelNode};
use rusty_components::{ColliderComponent, ColliderShape, TransformComponent};
use rusty_scene::{rehydrate, Scene};

/// By the whole's mesh, else its node's name. A lone LOD level is not a whole.
pub(crate) fn set_of<'a>(
    nodes: &[ModelNode],
    sets: &'a [BreakSet],
    sub: &str,
) -> Option<&'a BreakSet> {
    let plain = || sets.iter().filter(|s| !s.lod);
    let by_mesh = plain().find(|s| nodes[s.whole[0]].mesh.as_deref() == Some(sub));
    by_mesh.or_else(|| plain().find(|s| s.name == sub))
}

pub(crate) fn spawn_pieces(
    scene: &mut Scene,
    path: &str,
    asset: &Imported,
    nodes: &[ModelNode],
    set: &BreakSet,
    whole: u32,
) -> Result<(), String> {
    let worlds = worlds(nodes);
    let from = worlds[set.whole[0]].inverse();
    let mut pieces = Vec::with_capacity(set.pieces.len());
    for &index in &set.pieces {
        let Some(mesh) = nodes[index].mesh.as_deref() else {
            continue;
        };
        let name = Some(nodes[index].name.as_str());
        let id = instantiate_sub(scene, path, asset, mesh, name, Vec3::ZERO)?;
        scene.set_parent(id, Some(whole))?;
        if let Some(mut t) = scene.world.transform_mut(id) {
            *t = TransformComponent::from_matrix(from * worlds[index]);
        }
        pieces.push((id, index));
    }
    make_pieces(scene, asset, nodes, whole, &pieces);
    scene.update_all_colliders();
    Ok(())
}

/// `(entity, node)` pairs, already under the whole and placed.
pub(crate) fn make_pieces(
    scene: &mut Scene,
    asset: &Imported,
    nodes: &[ModelNode],
    whole: u32,
    pieces: &[(u32, usize)],
) {
    if !pieces.is_empty() {
        scene.world.set_breakable(whole, Some(Default::default()));
    }
    let worlds = worlds(nodes);
    let size = |index: usize| {
        let mesh = nodes[index].mesh.as_deref();
        let own = mesh.and_then(|m| asset.sub_mesh(m)).map_or(0.0, volume);
        own * placed_scale(worlds[index])
    };
    // Of the pieces' sum, not the whole's volume: an open whole has none worth dividing by.
    let total: f32 = pieces.iter().map(|&(_, i)| size(i)).sum();
    for &(id, index) in pieces {
        let share = match total > 0.0 {
            true => size(index) / total,
            false => 1.0 / pieces.len() as f32,
        };
        make_piece(scene, asset, nodes[index].mesh.as_deref(), id, share);
    }
}

fn placed_scale(world: Mat4) -> f32 {
    Mat3::from_mat4(world).determinant().abs()
}

fn make_piece(scene: &mut Scene, asset: &Imported, mesh: Option<&str>, id: u32, share: f32) {
    let bounds = mesh
        .and_then(|m| asset.sub_mesh(m))
        .and_then(|s| s.bounds());
    // Import settings may give one, with a collision mesh.
    let held = scene.world.collider(id).map(|c| (*c).clone());
    let mut collider =
        held.unwrap_or_else(|| ColliderComponent::from_mesh_bounds(true, Vec3::ZERO, Vec3::ZERO));
    if let ColliderShape::Mesh { convex, .. } = &mut collider.shape {
        *convex = true;
    }
    rehydrate::refit_collider(&mut collider, bounds);
    scene.world.set_collider(id, Some(collider));
    let mut body = crate::authoring::default_rigidbody();
    let whole_mass = body.mass;
    crate::authoring::physics::rigidbody::set_mass(&mut body, whole_mass * share);
    scene.world.set_rigidbody(id, Some(body));
    scene.world.set_active(id, false);
    rescale::stamp(scene, id);
}

/// For a whole spawned by reference.
pub(crate) fn attach(
    scene: &mut Scene,
    path: &str,
    asset: &Imported,
    sub: &str,
    whole: u32,
) -> Result<(), String> {
    let nodes = asset.node_tree();
    let sets = break_sets(&nodes).sets;
    match set_of(&nodes, &sets, sub) {
        Some(set) => spawn_pieces(scene, path, asset, &nodes, set, whole),
        None => Ok(()),
    }
}

/// For a reference naming a node, not a sub-object.
pub(crate) fn whole_mesh(asset: &Imported, name: &str) -> Option<String> {
    let nodes = asset.node_tree();
    let sets = break_sets(&nodes).sets;
    let set = set_of(&nodes, &sets, name)?;
    nodes[set.whole[0]].mesh.clone()
}

#[cfg(test)]
mod tests;
