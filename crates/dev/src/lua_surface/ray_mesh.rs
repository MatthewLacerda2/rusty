//! `Editor.BakeRayMesh` (`bake::ray_mesh`): what rays hit in an object's place, from a script.

use mlua::{Lua, Table, Value};

use rusty_scene::Scene;
use rusty_script::api::{put, ApiCell, Reg};

use crate::bake::ray_mesh::{bake_ray_mesh, DEFAULT_FILL};

pub(super) fn verbs(table: &Table, lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "BakeRayMesh",
        lua.create_function(
            move |lua, (id, name, options): (u32, String, Option<Table>)| {
                let refuse =
                    |why: String| mlua::Error::runtime(format!("Editor.BakeRayMesh: {why}"));
                let fill = fill_of(options).map_err(refuse)?;
                let scene = scene.get(lua)?;
                let mut scene = scene.borrow_mut();
                bake_ray_mesh(&mut scene, id, &name, fill).map_err(refuse)
            },
        ),
    )
}

fn fill_of(options: Option<Table>) -> Result<f32, String> {
    let mut fill = DEFAULT_FILL;
    for pair in options.iter().flat_map(|t| t.pairs::<Value, Value>()) {
        let (key, value) = pair.map_err(|e| e.to_string())?;
        let key = key.to_string().unwrap_or_default();
        if key != "fill" {
            return Err(format!("unknown option {key:?}; expected fill"));
        }
        fill = match value {
            Value::Number(n) => n as f32,
            Value::Integer(i) => i as f32,
            _ => return Err("fill must be a number".into()),
        };
    }
    Ok(fill)
}

#[cfg(test)]
#[path = "ray_mesh_tests.rs"]
mod tests;
