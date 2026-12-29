//! `Material.GetSurfaces`: what each slot of an entity's mesh is and how big its parts
//! are, measured on the mesh as it stands in the world.

use std::path::Path;

use glam::{Mat3, Vec3};
use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_asset::{import_cache, part_size, AssetRef, MaterialData};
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

/// One row per material slot, paired with the mesh's runs as they are drawn: a slot past
/// the last run draws it again. Empty without an entity or a mesh.
fn measure(scene: &Scene, id: u32) -> Vec<Slot> {
    let Some(mesh) = scene.world.mesh(id) else {
        return Vec::new();
    };
    let to_world = Mat3::from_mat4(scene.world.local_to_world(id));
    let positions: Vec<Vec3> = (mesh.vertices.iter())
        .map(|v| to_world * Vec3::from_array(v.position))
        .collect();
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
            // A mirroring scale turns every face's winding over.
            if to_world.determinant() < 0.0 {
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

/// The file's material for each run of the mesh's model; none for a primitive or a
/// mesh whose model cannot be read.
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
