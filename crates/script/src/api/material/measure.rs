//! `Material.GetSurfaces`: each slot's surface and part sizes, in the world.

use std::path::Path;

use glam::{Mat3, Mat4, Vec3};
use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_asset::{import_cache, part_size, AssetRef, MaterialData, Vertex};
use rusty_scene::Scene;

struct Slot {
    surface: Option<String>,
    part_m: Option<f32>,
    size: Option<part_size::PartSize>,
}

pub fn register(lua: &Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "GetSurfaces",
        lua.create_function(move |lua, id: EntityArg| {
            let slots = measure(&scene.get(lua)?.borrow(), id.read());
            let list = lua.create_table()?;
            for slot in slots {
                let row = lua.create_table()?;
                row.set("surface", slot.surface)?;
                row.set("part_m", slot.part_m)?;
                row.set("w10", slot.size.map(|s| s.w10))?;
                row.set("w50", slot.size.map(|s| s.w50))?;
                row.set("up", slot.size.map(|s| s.up))?;
                list.push(row)?;
            }
            Ok(list)
        }),
    )
}

/// One row per material slot: a slot past the last run draws that run again.
fn measure(scene: &Scene, id: u32) -> Vec<Slot> {
    let Some(mesh) = scene.world.mesh(id) else {
        return Vec::new();
    };
    let to_world = Mat3::from_mat4(scene.world.local_to_world(id));
    let positions: Vec<Vec3> = (mesh.vertices.iter())
        .map(|v| to_world * in_bind_pose(v, &mesh.bind_palette))
        .collect();
    // A mirroring object or armature turns every face's winding over.
    let bind = mesh.bind_palette.first().copied().unwrap_or(Mat4::IDENTITY);
    let mirrored = to_world.determinant() * Mat3::from_mat4(bind).determinant() < 0.0;
    let end = mesh.indices.len() as u32;
    let runs: Vec<_> = (mesh.index_ranges())
        .map(|r| r.start.min(end) as usize..r.end.min(end) as usize)
        .collect();
    let listed = scene.world.material(id).map_or(0, |m| m.materials.len());
    let told = told(mesh.asset_ref.as_deref());
    (0..runs.len().max(listed))
        .map(|slot| {
            let run = slot.min(runs.len().saturating_sub(1));
            let range = runs.get(run).cloned().unwrap_or(0..0);
            let mut indices = mesh.indices.get(range).unwrap_or_default().to_vec();
            if mirrored {
                indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            let material = told.get(run).and_then(Option::as_ref);
            Slot {
                surface: material.and_then(|m| m.surface.clone()),
                part_m: material.and_then(|m| m.part_m),
                size: part_size::measure(&positions, &indices),
            }
        })
        .collect()
}

/// `blend_joints` of `common.wgsl` over the bind palette.
fn in_bind_pose(vertex: &Vertex, palette: &[Mat4]) -> Vec3 {
    let position = Vec3::from_array(vertex.position);
    let weights = vertex.joint_weights;
    if palette.is_empty() || weights.iter().sum::<f32>() < 0.01 {
        return position;
    }
    let skin = (vertex.joint_indices.iter().zip(weights))
        .filter_map(|(&joint, weight)| palette.get(joint as usize).map(|m| *m * weight))
        .fold(Mat4::ZERO, |sum, m| sum + m);
    let skinned = skin * position.extend(1.0);
    skinned.truncate() / skinned.w
}

/// The file's material for each run; none where no model can be read.
fn told(reference: Option<&str>) -> Vec<Option<MaterialData>> {
    let Some(at) = reference.and_then(|r| AssetRef::parse(r).ok()) else {
        return Vec::new();
    };
    let Ok(asset) = import_cache::imported(Path::new(&at.path)) else {
        return Vec::new();
    };
    let Some(sub) = asset.sub_mesh(&at.sub_object) else {
        return Vec::new();
    };
    (sub.ranges.iter())
        .map(|r| r.material.and_then(|m| asset.materials.get(m).cloned()))
        .collect()
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
