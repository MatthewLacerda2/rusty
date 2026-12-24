use std::cell::RefCell;

use mlua::{Lua, Table};

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::{GrassMask, GrassRendererComponent as Grass};
use rusty_edit::authoring::rendering::grass_renderer as ops;
use rusty_scene::Scene;

const NS: &str = "GrassRenderer";

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    register_names(lua, &t, scene)?;
    register_numbers(lua, &t, scene)?;
    register_seed_and_mask(lua, &t, scene)?;
    register_shadows(lua, &t, scene)?;
    lua.globals().set(NS, t).map_err(|e| e.to_string())
}

fn err(message: String) -> mlua::Error {
    mlua::Error::RuntimeError(message)
}

fn get<T>(scene: &RefCell<Scene>, id: u32, read: impl FnOnce(&Grass) -> T) -> Option<T> {
    scene.borrow().world.grass_renderer(id).map(|g| read(&g))
}

fn set(scene: &RefCell<Scene>, id: u32, op: impl FnOnce(&mut Grass)) -> mlua::Result<()> {
    let mut s = scene.borrow_mut();
    let mut g = s
        .world
        .grass_renderer_mut(id)
        .ok_or_else(|| err(format!("entity {id} has no {NS}")))?;
    op(&mut g);
    Ok(())
}

type Name = (
    &'static str,
    fn(&Grass) -> Option<String>,
    fn(&mut Grass, &str),
);

fn register_names(lua: &Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let names: [Name; 3] = [
        ("Mesh", |g| g.mesh.clone(), ops::set_mesh),
        ("Material", |g| g.material.clone(), ops::set_material),
        (
            "MaskMap",
            |g| g.mask_map.as_ref().map(|m| m.as_str().to_string()),
            ops::set_mask_map,
        ),
    ];
    for (name, read, write) in names {
        let f = lua.create_function(move |lua, id: EntityArg| {
            Ok(get(&*scene.get(lua)?, id.read(), read).flatten())
        });
        put(t, &format!("Get{name}"), f)?;
        let verb = format!("Set{name}");
        let f = lua.create_function(move |lua, (id, to): (EntityArg, Option<String>)| {
            let id = id.live(NS, &verb)?;
            let to = to.unwrap_or_default();
            set(&*scene.get(lua)?, id, |g| write(g, &to))
        });
        put(t, &format!("Set{name}"), f)?;
    }
    Ok(())
}

type Number = (&'static str, fn(&Grass) -> f32, fn(&mut Grass, f32));

fn register_numbers(lua: &Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let numbers: [Number; 5] = [
        ("Density", |g| g.density, ops::set_density),
        ("Size", |g| g.size, ops::set_size),
        (
            "SizeVariation",
            |g| g.size_variation,
            ops::set_size_variation,
        ),
        ("MaxSlope", |g| g.max_slope, ops::set_max_slope),
        ("DrawDistance", |g| g.draw_distance, ops::set_draw_distance),
    ];
    for (name, read, write) in numbers {
        let f = lua
            .create_function(move |lua, id: EntityArg| Ok(get(&*scene.get(lua)?, id.read(), read)));
        put(t, &format!("Get{name}"), f)?;
        let verb = format!("Set{name}");
        let f = lua.create_function(move |lua, (id, to): (EntityArg, f32)| {
            let id = id.live(NS, &verb)?;
            set(&*scene.get(lua)?, id, |g| write(g, to))
        });
        put(t, &format!("Set{name}"), f)?;
    }
    Ok(())
}

fn register_seed_and_mask(lua: &Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read(), |g| g.seed))
    });
    put(t, "GetSeed", f)?;
    let f = lua.create_function(move |lua, (id, seed): (EntityArg, u32)| {
        let id = id.live(NS, "SetSeed")?;
        set(&*scene.get(lua)?, id, |g| ops::set_seed(g, seed))
    });
    put(t, "SetSeed", f)?;
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read(), |g| g.mask.name()))
    });
    put(t, "GetMask", f)?;
    let f = lua.create_function(move |lua, (id, name): (EntityArg, String)| {
        let id = id.live(NS, "SetMask")?;
        let mask = GrassMask::parse(&name)
            .ok_or_else(|| err(format!("unknown mask '{name}' ({})", GrassMask::names())))?;
        set(&*scene.get(lua)?, id, |g| ops::set_mask(g, mask))
    });
    put(t, "SetMask", f)
}

fn register_shadows(lua: &Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read(), |g| g.cast_shadows))
    });
    put(t, "GetCastShadows", f)?;
    let f = lua.create_function(move |lua, (id, on): (EntityArg, bool)| {
        let id = id.live(NS, "SetCastShadows")?;
        set(&*scene.get(lua)?, id, |g| ops::set_cast_shadows(g, on))
    });
    put(t, "SetCastShadows", f)
}
