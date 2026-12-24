use mlua::{Lua, Table};

use super::{ops, put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_scene::Scene;

pub fn register(lua: &Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        let cell = scene.get(lua)?;
        let s = cell.borrow();
        let mesh = s.world.mesh(id.read());
        Ok(mesh.and_then(|m| m.ray_mesh.clone()))
    });
    put(t, "GetRayMesh", f)?;
    let f = lua.create_function(move |lua, (id, name): (EntityArg, Option<String>)| {
        let id = id.live("Mesh", "SetRayMesh")?;
        let cell = scene.get(lua)?;
        if let Some(mut mesh) = cell.borrow_mut().world.mesh_mut(id) {
            ops::set_ray_mesh(&mut mesh, &name.unwrap_or_default());
        }
        Ok(())
    });
    put(t, "SetRayMesh", f)?;
    let f = lua.create_function(move |lua, id: EntityArg| {
        let cell = scene.get(lua)?;
        let s = cell.borrow();
        let color = s.world.mesh(id.read()).map(|m| m.ray_mesh_color);
        let [r, g, b] = color.unwrap_or([1.0; 3]);
        Ok((r, g, b))
    });
    put(t, "GetRayMeshColor", f)?;
    let f = lua.create_function(move |lua, (id, r, g, b): (EntityArg, f32, f32, f32)| {
        let id = id.live("Mesh", "SetRayMeshColor")?;
        let cell = scene.get(lua)?;
        if let Some(mut mesh) = cell.borrow_mut().world.mesh_mut(id) {
            ops::set_ray_mesh_color(&mut mesh, [r, g, b]);
        }
        Ok(())
    });
    put(t, "SetRayMeshColor", f)
}

#[cfg(test)]
#[path = "ray_tests.rs"]
mod tests;
