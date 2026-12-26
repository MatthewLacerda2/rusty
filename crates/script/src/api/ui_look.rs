use glam::{Vec2, Vec4};
use mlua::{Table, Value, Variadic};

use super::lua_json::{recipe_from_lua, to_lua};
use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::{ShapeGlow, ShapeShadow, UiBlend, UiGradient};
use rusty_scene::Scene;

pub(super) struct BlendAccess {
    pub(super) get: fn(&Scene, u32) -> Option<UiBlend>,
    pub(super) set: fn(&mut Scene, u32, UiBlend),
}

pub(super) struct GradientAccess {
    pub(super) get: fn(&Scene, u32) -> Option<Option<UiGradient>>,
    pub(super) set: fn(&mut Scene, u32, Option<UiGradient>),
}

pub(super) struct EffectsAccess {
    pub(super) get: fn(&Scene, u32) -> Option<(ShapeShadow, ShapeGlow)>,
    pub(super) set_shadow: fn(&mut Scene, u32, (Vec2, f32, Vec4)),
    pub(super) set_glow: fn(&mut Scene, u32, (f32, f32, Vec4)),
}

pub(super) fn register_effects(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    (namespace, access): (&'static str, EffectsAccess),
) -> Reg {
    let EffectsAccess {
        get,
        set_shadow,
        set_glow,
    } = access;
    let shadow = move |s: &Scene, id: u32| {
        let s = get(s, id).map(|(s, _)| s);
        let (lead, color) = s
            .map(|s| ([s.offset.x, s.offset.y, s.blur], s.color))
            .unwrap_or_default();
        lead.into_iter().chain(color.to_array()).collect()
    };
    let glow = move |s: &Scene, id: u32| {
        let g = get(s, id).map(|(_, g)| g);
        let (lead, color) = g
            .map(|g| ([g.size, g.intensity], g.color))
            .unwrap_or_default();
        lead.into_iter().chain(color.to_array()).collect()
    };
    let color = |v: &[f32]| Vec4::new(v[0], v[1], v[2], v[3]);
    register_numbers(lua, table, scene, (namespace, "Shadow", 7), shadow, {
        move |s, id, v| set_shadow(s, id, (Vec2::new(v[0], v[1]), v[2], color(&v[3..])))
    })?;
    register_numbers(lua, table, scene, (namespace, "Glow", 6), glow, {
        move |s, id, v| set_glow(s, id, (v[0], v[1], color(&v[2..])))
    })
}

fn register_numbers(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    (namespace, suffix, count): (&'static str, &'static str, usize),
    get: impl Fn(&Scene, u32) -> Vec<f32> + 'static,
    set: impl Fn(&mut Scene, u32, &[f32]) + 'static,
) -> Reg {
    put(
        table,
        &format!("Get{suffix}"),
        lua.create_function(move |lua, id: EntityArg| {
            let numbers = get(&scene.get(lua)?.borrow(), id.read());
            Ok(Variadic::from_iter(numbers))
        }),
    )?;
    let verb = format!("Set{suffix}");
    put(
        table,
        &format!("Set{suffix}"),
        lua.create_function(move |lua, (id, v): (EntityArg, Variadic<f32>)| {
            let id = id.live(namespace, &verb)?;
            if v.len() < count {
                let msg = format!("{namespace}.{verb} expects {count} numbers");
                return Err(mlua::Error::RuntimeError(msg));
            }
            set(&mut scene.get(lua)?.borrow_mut(), id, &v);
            Ok(())
        }),
    )
}

/// `Get/SetBlend` on `table`. The getter returns `"None"` without the component;
/// an unknown name is ignored.
pub(super) fn register_blend(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    (namespace, access): (&'static str, BlendAccess),
) -> Reg {
    let BlendAccess { get, set } = access;
    put(
        table,
        "GetBlend",
        lua.create_function(move |lua, id: EntityArg| {
            let blend = get(&scene.get(lua)?.borrow(), id.read());
            Ok(blend.map_or("None", UiBlend::name).to_string())
        }),
    )?;
    put(
        table,
        "SetBlend",
        lua.create_function(move |lua, (id, name): (EntityArg, String)| {
            let id = id.live(namespace, "SetBlend")?;
            if let Some(blend) = UiBlend::parse(&name) {
                set(&mut scene.get(lua)?.borrow_mut(), id, blend);
            }
            Ok(())
        }),
    )
}

pub(super) fn register_gradient(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    (namespace, access): (&'static str, GradientAccess),
) -> Reg {
    let GradientAccess { get, set } = access;
    put(
        table,
        "GetGradient",
        lua.create_function(move |lua, id: EntityArg| {
            let Some(Some(g)) = get(&scene.get(lua)?.borrow(), id.read()) else {
                return Ok(Value::Nil);
            };
            to_lua(lua, &g)
        }),
    )?;
    put(
        table,
        "SetGradient",
        lua.create_function(move |lua, (id, value): (EntityArg, Value)| {
            let id = id.live(namespace, "SetGradient")?;
            let g = match value {
                Value::Nil => None,
                v => Some(recipe_from_lua::<UiGradient>(&v).map_err(mlua::Error::RuntimeError)?),
            };
            set(&mut scene.get(lua)?.borrow_mut(), id, g);
            Ok(())
        }),
    )
}
