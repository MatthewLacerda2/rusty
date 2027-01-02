//! Max draw distance matches Unreal's *Max Draw Distance*; min screen size matches Unity
//! `LODGroup`'s relative height. Without a Mesh a getter
//! returns the field's default. Whether a camera culled
//! the mesh this frame is the renderer's and not readable: the sim never depends on it.

use mlua::{FromLua, IntoLua, Lua, Table};

mod library;
mod ray;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::MeshComponent;
use rusty_edit::authoring::rendering::mesh as ops;
use rusty_scene::Scene;

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    let distance: Pair<f32> = (0.0, |m| m.max_draw_distance, ops::set_max_draw_distance);
    register_pair(lua, &t, scene, "MaxDrawDistance", distance)?;
    let size: Pair<f32> = (0.0, |m| m.min_screen_size, ops::set_min_screen_size);
    register_pair(lua, &t, scene, "MinScreenSize", size)?;
    let picked = MeshComponent::PICKED_LOD;
    let force: Pair<i32> = (picked, |m| m.force_mesh_lod, ops::set_force_mesh_lod);
    register_pair(lua, &t, scene, "ForceMeshLod", force)?;
    let bias: Pair<f32> = (1.0, |m| m.mesh_lod_bias, ops::set_mesh_lod_bias);
    register_pair(lua, &t, scene, "MeshLodBias", bias)?;
    library::register(lua, &t, scene)?;
    ray::register(lua, &t, scene)?;
    lua.globals().set("Mesh", t).map_err(|e| e.to_string())
}

/// What it reads without a Mesh, its getter and its setter.
type Pair<T> = (T, fn(&MeshComponent) -> T, fn(&mut MeshComponent, T));

fn register_pair<T: Copy + FromLua + IntoLua + 'static>(
    lua: &Lua,
    t: &Table,
    scene: ApiCell<Scene>,
    name: &str,
    (unset, get, set): Pair<T>,
) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        let cell = scene.get(lua)?;
        let s = cell.borrow();
        Ok(s.world.mesh(id.read()).map_or(unset, |m| get(&m)))
    });
    put(t, &format!("Get{name}"), f)?;
    let verb = format!("Set{name}");
    let f = lua.create_function(move |lua, (id, value): (EntityArg, T)| {
        let id = id.live("Mesh", &verb)?;
        let cell = scene.get(lua)?;
        if let Some(mut mesh) = cell.borrow_mut().world.mesh_mut(id) {
            set(&mut mesh, value);
        }
        Ok(())
    });
    put(t, &format!("Set{name}"), f)
}
