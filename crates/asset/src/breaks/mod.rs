//! A model made to break: `Vase` is the whole, `Vase_BREAK0`, … the pieces, modelled in place.
//! A piece's whole is the mesh node so named (or its `_LOD<n>` levels) beside it, or its parent.

mod volume;

use std::path::Path;

use crate::lod::{node_lod, numbered, split_duplicate};
use crate::model_node::ModelNode;
use crate::ImportedAsset;

pub use volume::volume;

/// Node indices, each list in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakSet {
    /// Blender's duplicate suffix kept: `Vase.001`.
    pub name: String,
    /// One node, or the levels of a LOD set.
    pub whole: Vec<usize>,
    pub lod: bool,
    pub pieces: Vec<usize>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Breaks {
    pub sets: Vec<BreakSet>,
    pub warnings: Vec<String>,
}

/// `Vase_BREAK1.001` → `Vase`, 1, `.001`. A name with a level on it too is not a piece.
pub fn node_break(name: &str) -> Option<(&str, u32, &str)> {
    let (stem, dup) = split_duplicate(name);
    let (base, n) = numbered(stem, "break")?;
    numbered(base, "lod").is_none().then_some((base, n, dup))
}

fn has_both(name: &str) -> bool {
    let stem = split_duplicate(name).0;
    let under = |outer: &str, inner: &str| {
        numbered(stem, outer).is_some_and(|(base, _)| numbered(base, inner).is_some())
    };
    under("break", "lod") || under("lod", "break")
}

/// The node of that name among those `near` accepts, else its LOD levels.
fn whole_of(
    nodes: &[ModelNode],
    name: &str,
    near: impl Fn(usize) -> bool,
) -> Option<(Vec<usize>, bool)> {
    let meshes = || (0..nodes.len()).filter(|&i| nodes[i].mesh.is_some());
    if let Some(plain) = meshes().find(|&i| near(i) && nodes[i].name == name) {
        return Some((vec![plain], false));
    }
    let level = |&i: &usize| {
        node_lod(&nodes[i].name).is_some_and(|(base, _, dup)| format!("{base}{dup}") == name)
    };
    let first = meshes().find(|i| near(*i) && level(i))?;
    let parent = nodes[first].parent;
    let levels = meshes()
        .filter(level)
        .filter(|&i| nodes[i].parent == parent);
    Some((levels.collect(), true))
}

pub fn break_sets(nodes: &[ModelNode]) -> Breaks {
    let mut found = Breaks::default();
    let mut orphans: Vec<(String, Vec<&str>)> = Vec::new();
    let mut both = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if node.mesh.is_none() {
            continue;
        }
        if has_both(&node.name) {
            both.push(node.name.as_str());
        }
        let Some((base, _, dup)) = node_break(&node.name) else {
            continue;
        };
        let name = format!("{base}{dup}");
        let beside = whole_of(nodes, &name, |i| nodes[i].parent == node.parent);
        let whole = beside.or_else(|| whole_of(nodes, &name, |i| Some(i) == node.parent));
        let Some((whole, lod)) = whole else {
            match orphans.iter_mut().find(|(n, _)| *n == name) {
                Some((_, pieces)) => pieces.push(&node.name),
                None => orphans.push((name, vec![&node.name])),
            }
            continue;
        };
        match found.sets.iter_mut().find(|s| s.whole == whole) {
            Some(set) => set.pieces.push(index),
            None => found.sets.push(BreakSet {
                name,
                whole,
                lod,
                pieces: vec![index],
            }),
        }
    }
    found.warnings = warnings(orphans, &both);
    found
}

fn warnings(orphans: Vec<(String, Vec<&str>)>, both: &[&str]) -> Vec<String> {
    let mut said: Vec<String> = orphans
        .into_iter()
        .map(|(name, pieces)| {
            format!(
                "no whole model `{name}` (or `{name}_LOD0`) beside the break pieces {}: they \
                 import as separate objects",
                pieces.join(", ")
            )
        })
        .collect();
    if !both.is_empty() {
        said.push(format!(
            "a name with both _LOD and _BREAK is not supported, so these import as plain \
             objects: {}",
            both.join(", ")
        ));
    }
    said
}

/// Said by the import: once a parse.
pub(crate) fn warn(path: &Path, asset: &ImportedAsset) {
    for warning in break_sets(&asset.node_tree()).warnings {
        log::warn!("[Asset] {}: {warning}", path.display());
    }
}

#[cfg(test)]
mod tests;
