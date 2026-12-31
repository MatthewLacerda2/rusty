use glam::BVec3;
use mlua::{Lua, Table};

use super::super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_edit::authoring::physics::rigidbody as rb_ops;
use rusty_scene::Scene;

/// Unity's `RigidbodyConstraints`: each name with the position and rotation axes it freezes.
/// The one-axis names come first: `GetConstraints` answers with those alone.
const NAMES: [(&str, BVec3, BVec3); 10] = [
    ("FreezePositionX", X, NONE),
    ("FreezePositionY", Y, NONE),
    ("FreezePositionZ", Z, NONE),
    ("FreezeRotationX", NONE, X),
    ("FreezeRotationY", NONE, Y),
    ("FreezeRotationZ", NONE, Z),
    ("FreezePosition", BVec3::TRUE, NONE),
    ("FreezeRotation", NONE, BVec3::TRUE),
    ("FreezeAll", BVec3::TRUE, BVec3::TRUE),
    ("None", NONE, NONE),
];
const SINGLE_AXIS: usize = 6;
const NONE: BVec3 = BVec3::FALSE;
const X: BVec3 = BVec3::new(true, false, false);
const Y: BVec3 = BVec3::new(false, true, false);
const Z: BVec3 = BVec3::new(false, false, true);

/// One name, or an array of them.
fn parse(names: mlua::Value) -> mlua::Result<(BVec3, BVec3)> {
    let names: Vec<String> = match names {
        mlua::Value::String(one) => vec![one.to_str()?.to_string()],
        mlua::Value::Table(many) => many.sequence_values().collect::<mlua::Result<_>>()?,
        other => {
            return Err(mlua::Error::RuntimeError(format!(
                "SetConstraints: wants a constraint's name or an array of them, got {}",
                other.type_name()
            )))
        }
    };
    let mut frozen = (NONE, NONE);
    for name in names {
        let known = NAMES.iter().find(|n| n.0.eq_ignore_ascii_case(&name));
        let &(_, position, rotation) = known.ok_or_else(|| {
            mlua::Error::RuntimeError(format!(
                "SetConstraints: unknown constraint {name:?} (want one of {})",
                NAMES.map(|n| n.0).join(", ")
            ))
        })?;
        frozen = (frozen.0 | position, frozen.1 | rotation);
    }
    Ok(frozen)
}

pub(super) fn register(lua: &Lua, table: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        let scene = &*scene.get(lua)?;
        let world = &scene.borrow().world;
        let held = world.rigidbody(id.read());
        let (position, rotation) =
            held.map_or((NONE, NONE), |rb| (rb.freeze_position, rb.freeze_rotation));
        let names = NAMES[..SINGLE_AXIS].iter();
        let on = names.filter(|n| (n.1 & position | n.2 & rotation).any());
        lua.create_sequence_from(on.map(|n| n.0))
    });
    put(table, "GetConstraints", f)?;
    let f = lua.create_function(move |lua, (id, names): (EntityArg, mlua::Value)| {
        let id = id.live("Physics", "SetConstraints")?;
        let (position, rotation) = parse(names)?;
        if let Some(mut rb) = scene.get(lua)?.borrow_mut().world.rigidbody_mut(id) {
            rb_ops::set_freeze_position(&mut rb, position);
            rb_ops::set_freeze_rotation(&mut rb, rotation);
        }
        Ok(())
    });
    put(table, "SetConstraints", f)
}
