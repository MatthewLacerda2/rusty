use std::cell::RefCell;

use glam::Vec3;
use mlua::{Function, Lua, Table};

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::scripting::callbacks::ON_BREAK;
use crate::scripting::instances;
use rusty_components::BreakableComponent;
use rusty_edit::authoring::physics::breakable as ops;
use rusty_physics::{break_whole, breakable_above, Broken, PhysicsWorld};
use rusty_scene::Scene;

type Get = fn(&BreakableComponent) -> f32;
type Set = fn(&mut BreakableComponent, f32);
pub(super) type Cells = (ApiCell<Scene>, ApiCell<Option<PhysicsWorld>>);

pub fn register(lua: &Lua, scene: ApiCell<Scene>, physics: ApiCell<Option<PhysicsWorld>>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    let f = lua.create_function(move |lua, (id, opts): (EntityArg, Option<Table>)| {
        let id = id.live("Breakable", "Break")?;
        let point = point_of(opts)?;
        let cells = (&*scene.get(lua)?, &*physics.get(lua)?);
        let Some(broken) = break_one(cells, id, point) else {
            return Ok(false);
        };
        tell(lua, &broken)?;
        Ok(true)
    });
    put(&t, "Break", f)?;
    let f = lua.create_function(move |lua, id: EntityArg| {
        let scene = scene.get(lua)?;
        let scene = scene.borrow();
        let found = scene.world.breakable(id.read());
        Ok(found.is_some_and(|b| b.broken))
    });
    put(&t, "IsBroken", f)?;
    let fields: [(&str, Get, Set); 4] = [
        (
            "DamageThreshold",
            |b| b.damage_threshold,
            ops::set_damage_threshold,
        ),
        (
            "ImpactThreshold",
            |b| b.impact_threshold,
            ops::set_impact_threshold,
        ),
        ("Impulse", |b| b.impulse, ops::set_impulse),
        ("Lifetime", |b| b.lifetime, ops::set_lifetime),
    ];
    for (name, get, set) in fields {
        pair(lua, &t, scene, name, (get, set))?;
    }
    lua.globals().set("Breakable", t).map_err(|e| e.to_string())
}

fn pair(
    lua: &Lua,
    t: &Table,
    scene: ApiCell<Scene>,
    name: &'static str,
    (get, set): (Get, Set),
) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        let scene = scene.get(lua)?;
        let scene = scene.borrow();
        Ok(scene.world.breakable(id.read()).map_or(0.0, |b| get(&b)))
    });
    put(t, &format!("Get{name}"), f)?;
    let verb = format!("Set{name}");
    let f = lua.create_function(move |lua, (id, v): (EntityArg, f32)| {
        let id = id.live("Breakable", &verb)?;
        if let Some(mut b) = scene.get(lua)?.borrow_mut().world.breakable_mut(id) {
            set(&mut b, v);
        }
        Ok(())
    });
    put(t, &format!("Set{name}"), f)
}

fn point_of(opts: Option<Table>) -> mlua::Result<Option<Vec3>> {
    let point = match opts {
        Some(o) => o.get::<Option<Table>>("point")?,
        None => None,
    };
    let Some(p) = point else {
        return Ok(None);
    };
    let point = Vec3::new(p.get("x")?, p.get("y")?, p.get("z")?);
    if !point.is_finite() {
        let why = "Breakable.Break: opts.point must be finite";
        return Err(mlua::Error::RuntimeError(why.into()));
    }
    Ok(Some(point))
}

fn break_one(
    (scene, physics): (&RefCell<Scene>, &RefCell<Option<PhysicsWorld>>),
    id: u32,
    point: Option<Vec3>,
) -> Option<Broken> {
    let physics = physics.borrow();
    break_whole(&mut scene.borrow_mut(), physics.as_ref(), id, point)
}

/// `damage` against the nearest whole from `struck` up. The caller tells its scripts.
pub(super) fn hit(
    lua: &Lua,
    (scene, physics): Cells,
    struck: u32,
    damage: f64,
    point: Option<Vec3>,
) -> mlua::Result<Option<Broken>> {
    let scene = &*scene.get(lua)?;
    let whole = {
        let scene = scene.borrow();
        let whole = breakable_above(&scene.world, struck);
        whole.filter(|&w| {
            let threshold = scene.world.breakable(w).map(|b| b.damage_threshold);
            damage > 0.0 && threshold.is_some_and(|t| damage >= f64::from(t))
        })
    };
    let physics = &*physics.get(lua)?;
    Ok(whole.and_then(|w| break_one((scene, physics), w, point)))
}

pub(super) fn strike(
    lua: &Lua,
    cells: Cells,
    struck: u32,
    damage: f64,
    point: Option<Vec3>,
) -> mlua::Result<()> {
    match hit(lua, cells, struck, damage, point)? {
        Some(broken) => tell(lua, &broken),
        None => Ok(()),
    }
}

pub(super) fn tell(lua: &Lua, broken: &Broken) -> mlua::Result<()> {
    for script in instances::handlers(lua, broken.id, ON_BREAK)? {
        let point = lua.create_table()?;
        point.set("x", broken.point.x)?;
        point.set("y", broken.point.y)?;
        point.set("z", broken.point.z)?;
        let f: Function = script.get(ON_BREAK)?;
        f.call::<()>((broken.id, point))?;
    }
    Ok(())
}
