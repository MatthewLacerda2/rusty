//! The tip's rotation goal on a two-bone IK constraint (Unity's `SetIKRotation`).

use glam::Vec3;
use mlua::Table;

use super::ik::with_ik;
use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::scripting::ConsoleLogs;
use rusty_components::transform::from_euler_degrees;
use rusty_components::{IkConstraint, IkRotation};
use rusty_scene::Scene;

/// Sets the goal on a two-bone constraint; an aim chain has no tip to turn, so it
/// refuses with a warning, like Unity's rig constraints ignoring a goal they lack.
fn set_goal(
    scene: &std::cell::RefCell<Scene>,
    console: &std::cell::RefCell<ConsoleLogs>,
    (func, id, name): (&str, u32, &str),
    f: impl FnOnce(&mut IkConstraint),
) -> bool {
    let mut refused = false;
    let found = with_ik(scene, console, (func, id, name), |c| {
        if c.is_two_bone() {
            f(c);
        } else {
            refused = true;
        }
    });
    if refused {
        console.borrow_mut().warn(format!(
            "Animator.{func}: '{name}' is an aim chain, which has no tip rotation"
        ));
    }
    found && !refused
}

/// `SetIKRotation(id, name, x, y, z)` (world Euler degrees), `SetIKRotationEntity(id, name,
/// entity)`, `SetIKRotationWeight(id, name, w)` (clamped to `[0, 1]`) and
/// `GetIKRotationWeight(id, name)`.
pub(super) fn register(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    console: ApiCell<ConsoleLogs>,
) -> Reg {
    register_goal(lua, table, scene, console)?;
    register_weight(lua, table, scene, console)
}

fn register_goal(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    console: ApiCell<ConsoleLogs>,
) -> Reg {
    put(
        table,
        "SetIKRotation",
        lua.create_function(
            move |lua, (id, name, x, y, z): (EntityArg, String, f32, f32, f32)| {
                let id = id.live("Animator", "SetIKRotation")?;
                let goal = IkRotation::Fixed(from_euler_degrees(Vec3::new(x, y, z)));
                Ok(set_goal(
                    &*scene.get(lua)?,
                    &*console.get(lua)?,
                    ("SetIKRotation", id, &name),
                    |c| c.rotation = Some(goal),
                ))
            },
        ),
    )?;
    put(
        table,
        "SetIKRotationEntity",
        lua.create_function(
            move |lua, (id, name, target): (EntityArg, String, EntityArg)| {
                let id = id.live("Animator", "SetIKRotationEntity")?;
                let target = target.live("Animator", "SetIKRotationEntity")?;
                Ok(set_goal(
                    &*scene.get(lua)?,
                    &*console.get(lua)?,
                    ("SetIKRotationEntity", id, &name),
                    |c| c.rotation = Some(IkRotation::Entity(target)),
                ))
            },
        ),
    )
}

fn register_weight(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    console: ApiCell<ConsoleLogs>,
) -> Reg {
    put(
        table,
        "SetIKRotationWeight",
        lua.create_function(move |lua, (id, name, w): (EntityArg, String, f32)| {
            let id = id.live("Animator", "SetIKRotationWeight")?;
            let w = w.clamp(0.0, 1.0);
            Ok(set_goal(
                &*scene.get(lua)?,
                &*console.get(lua)?,
                ("SetIKRotationWeight", id, &name),
                |c| c.rotation_weight = w,
            ))
        }),
    )?;
    put(
        table,
        "GetIKRotationWeight",
        lua.create_function(move |lua, (id, name): (EntityArg, String)| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let mut anim = scene.world.animator_mut(id.read());
            Ok(anim
                .as_mut()
                .and_then(|a| a.ik_mut(&name).map(|c| c.rotation_weight)))
        }),
    )
}
