//! A glTF `skin` as pure-data [`SkinData`], keyed by mesh index: a skin binds to a
//! mesh through a node referencing both. Globals are re-expressed relative to the skinned
//! node so the palette is mesh-local, as the GPU skinning path expects.

use super::import::File;
use crate::mesh_data::{JointTransform, SkinData, Vertex};
use glam::{Mat4, Quat, Vec3};
use rusty_core::collections::{Map, Set};

fn node_globals(document: &gltf::Document) -> Map<usize, Mat4> {
    let mut globals = Map::default();
    for scene in document.scenes() {
        for node in scene.nodes() {
            walk(&node, Mat4::IDENTITY, &mut globals);
        }
    }
    globals
}

fn walk(node: &gltf::Node, parent: Mat4, out: &mut Map<usize, Mat4>) {
    let global = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
    out.insert(node.index(), global);
    for child in node.children() {
        walk(&child, global, out);
    }
}

fn node_parents(document: &gltf::Document) -> Map<usize, usize> {
    let mut parents = Map::default();
    for node in document.nodes() {
        for child in node.children() {
            parents.insert(child.index(), node.index());
        }
    }
    parents
}

fn local_transform(node: &gltf::Node) -> JointTransform {
    let (t, r, s) = node.transform().decomposed();
    JointTransform {
        translation: Vec3::from_array(t),
        rotation: Quat::from_array(r),
        scale: Vec3::from_array(s),
    }
}

/// Joints are emitted in `skin.joints()` order, the order the per-vertex `JOINTS_0`
/// indices reference.
pub(super) fn skins_by_mesh(file: &File) -> Map<usize, SkinData> {
    let document = file.document;
    let globals = node_globals(document);
    let parents = node_parents(document);
    let mut out = Map::default();

    for node in document.nodes() {
        let (Some(mesh), Some(skin)) = (node.mesh(), node.skin()) else {
            continue;
        };
        let mesh_inverse = globals
            .get(&node.index())
            .copied()
            .unwrap_or(Mat4::IDENTITY)
            .inverse();
        out.insert(
            mesh.index(),
            build_skin(&skin, file, &globals, &parents, mesh_inverse),
        );
    }
    out
}

fn inverse_binds(skin: &gltf::Skin, file: &File, joints: usize) -> Vec<Mat4> {
    let reader = skin.reader(|b| file.data(b));
    let mut inverse_bind: Vec<Mat4> = match reader.read_inverse_bind_matrices() {
        Some(matrices) => matrices.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
        None => Vec::new(),
    };
    if !inverse_bind.is_empty() && inverse_bind.len() != joints {
        log::warn!(
            "[Asset] {}: skin {}: {} inverse-bind matrices for {joints} joints; the missing are identity",
            file.name,
            skin.index(),
            inverse_bind.len(),
        );
    }
    // Omitted inverse-bind matrices are identity by the spec.
    inverse_bind.resize(joints, Mat4::IDENTITY);
    inverse_bind
}

fn build_skin(
    skin: &gltf::Skin,
    file: &File,
    globals: &Map<usize, Mat4>,
    parents: &Map<usize, usize>,
    mesh_inverse: Mat4,
) -> SkinData {
    let joints: Vec<gltf::Node> = skin.joints().collect();
    let inverse_bind = inverse_binds(skin, file, joints.len());
    skeleton(&joints, inverse_bind, globals, parents, mesh_inverse)
}

/// Every node under the topmost animated nodes, as if a mesh sat at the origin.
pub(super) fn animated_rig(file: &File) -> Option<SkinData> {
    let document = file.document;
    let parents = node_parents(document);
    let targeted: Set<usize> = (document.animations())
        .flat_map(|a| {
            a.channels()
                .map(|c| c.target().node().index())
                .collect::<Vec<_>>()
        })
        .collect();
    let under_target = |mut node: usize| {
        for _ in 0..document.nodes().len() {
            let Some(&up) = parents.get(&node) else {
                return false;
            };
            if targeted.contains(&up) {
                return true;
            }
            node = up;
        }
        false
    };
    let (mut joints, mut seen) = (Vec::new(), Set::default());
    for node in document.nodes() {
        let i = node.index();
        if targeted.contains(&i) && !under_target(i) {
            subtree(&node, &mut joints, &mut seen);
        }
    }
    if joints.is_empty() {
        return None;
    }
    let all: Vec<gltf::Node> = document.nodes().collect();
    let nodes: Vec<gltf::Node> = joints.iter().map(|&i| all[i].clone()).collect();
    let globals = node_globals(document);
    let at = |n: &gltf::Node| globals.get(&n.index()).copied().unwrap_or(Mat4::IDENTITY);
    let inverse_bind = nodes.iter().map(|n| at(n).inverse()).collect();
    Some(skeleton(
        &nodes,
        inverse_bind,
        &globals,
        &parents,
        Mat4::IDENTITY,
    ))
}

fn subtree(node: &gltf::Node, out: &mut Vec<usize>, seen: &mut Set<usize>) {
    if !seen.insert(node.index()) {
        return;
    }
    out.push(node.index());
    for child in node.children() {
        subtree(&child, out, seen);
    }
}

fn skeleton(
    joints: &[gltf::Node],
    inverse_bind: Vec<Mat4>,
    globals: &Map<usize, Mat4>,
    parents: &Map<usize, usize>,
    mesh_inverse: Mat4,
) -> SkinData {
    let joint_nodes: Vec<usize> = joints.iter().map(|j| j.index()).collect();
    let slot_of: Map<usize, usize> = joint_nodes
        .iter()
        .enumerate()
        .map(|(slot, &node)| (node, slot))
        .collect();
    let bind_global = joints
        .iter()
        .map(|joint| {
            mesh_inverse
                * globals
                    .get(&joint.index())
                    .copied()
                    .unwrap_or(Mat4::IDENTITY)
        })
        .collect();
    let local_bind = joints.iter().map(local_transform).collect();
    let names = joints
        .iter()
        .enumerate()
        .map(|(slot, j)| {
            j.name()
                .map_or_else(|| format!("joint_{slot}"), str::to_string)
        })
        .collect();
    let joint_parents = joint_nodes
        .iter()
        .map(|node| parents.get(node).and_then(|p| slot_of.get(p)).copied())
        .collect();

    SkinData {
        inverse_bind,
        bind_global,
        local_bind,
        parents: joint_parents,
        joint_nodes,
        mesh_inverse,
        names,
    }
}

/// The palette has no matrix for a joint the skin lacks.
pub(super) fn drop_stray_influences(
    vertices: &mut [Vertex],
    joints: usize,
    file: &str,
    mesh: &str,
) {
    let mut dropped = 0;
    for v in vertices.iter_mut() {
        for (joint, weight) in v.joint_indices.iter_mut().zip(&mut v.joint_weights) {
            if *joint as usize >= joints {
                dropped += 1;
                (*joint, *weight) = (0, 0.0);
            }
        }
    }
    if dropped > 0 {
        rusty_core::warn_held!(
            "[Asset] {file}: mesh '{mesh}': {dropped} joint influences name none of the skin's {joints} joints; dropped"
        );
    }
}
