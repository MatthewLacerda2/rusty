use mlua::IntoLuaMulti;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::WarpTarget;
use rusty_edit::authoring::animator as animator_ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    register_settings(lua, table, scene)?;
    register_bake(lua, table, scene)?;
    register_get_root_motion(lua, table, scene)?;
    register_warp(lua, table, scene)
}

fn register_settings(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetApplyRootMotion",
        lua.create_function(move |lua, (id, apply): (EntityArg, bool)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Animator", "SetApplyRootMotion")?;
            if let Some(mut c) = scene.borrow_mut().world.animator_mut(id) {
                animator_ops::set_apply_root_motion(&mut c, apply);
            }
            Ok(())
        }),
    )?;
    put(
        table,
        "GetApplyRootMotion",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene.world.animator(id.read()).map(|a| a.apply_root_motion))
        }),
    )?;
    put(
        table,
        "SetRootBone",
        lua.create_function(move |lua, (id, bone): (EntityArg, String)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Animator", "SetRootBone")?;
            if let Some(mut c) = scene.borrow_mut().world.animator_mut(id) {
                animator_ops::set_root_bone(&mut c, bone);
            }
            Ok(())
        }),
    )?;
    put(
        table,
        "GetRootBone",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene.world.animator(id.read()).map(|a| a.root_bone.clone()))
        }),
    )
}

type Bake = fn(&mut rusty_components::AnimatorComponent, bool);
type Baked = fn(&rusty_components::AnimatorComponent) -> bool;

/// Unity's two *Bake Into Pose* switches: the root bone's turn, and its XZ travel.
fn register_bake(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    let switches: [(&'static str, &'static str, Bake, Baked); 2] = [
        (
            "SetBakeRotationIntoPose",
            "GetBakeRotationIntoPose",
            animator_ops::set_bake_rotation_into_pose,
            |a| a.bake_rotation_into_pose,
        ),
        (
            "SetBakePositionXZIntoPose",
            "GetBakePositionXZIntoPose",
            animator_ops::set_bake_position_xz_into_pose,
            |a| a.bake_position_xz_into_pose,
        ),
    ];
    for (set, get, write, read) in switches {
        put(
            table,
            set,
            lua.create_function(move |lua, (id, bake): (EntityArg, bool)| {
                let scene = &*scene.get(lua)?;
                let id = id.live("Animator", set)?;
                if let Some(mut c) = scene.borrow_mut().world.animator_mut(id) {
                    write(&mut c, bake);
                }
                Ok(())
            }),
        )?;
        put(
            table,
            get,
            lua.create_function(move |lua, id: EntityArg| {
                let scene = &*scene.get(lua)?;
                let scene = scene.borrow();
                Ok(scene.world.animator(id.read()).map(|a| read(&a)))
            }),
        )?;
    }
    Ok(())
}

/// `GetRootMotion`: the last step's world-space delta and yaw (degrees).
fn register_get_root_motion(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "GetRootMotion",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            match scene.world.animator(id.read()).map(|a| a.root_motion.last) {
                Some(m) => {
                    let p = m.position;
                    (p.x, p.y, p.z, m.yaw.to_degrees()).into_lua_multi(lua)
                }
                None => Ok(mlua::MultiValue::new()),
            }
        }),
    )
}

type WarpArgs = (EntityArg, String, f32, f32, f32, Option<f32>);

/// `SetWarpTarget(id, name, x, y, z [, yaw])` (yaw in degrees) and `ClearWarpTarget(id, name)`;
/// each returns whether the entity has an Animator.
fn register_warp(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetWarpTarget",
        lua.create_function(move |lua, (id, name, x, y, z, yaw): WarpArgs| {
            let id = id.live("Animator", "SetWarpTarget")?;
            let numbers = [x, y, z, yaw.unwrap_or(0.0)];
            if numbers.iter().any(|n| !n.is_finite()) {
                return Err(mlua::Error::RuntimeError(format!(
                    "Animator.SetWarpTarget: x, y, z and yaw must be finite numbers, got {x}, {y}, {z}, {yaw:?}"
                )));
            }
            let target = WarpTarget {
                name,
                position: glam::Vec3::new(x, y, z),
                yaw: yaw.map(f32::to_radians),
            };
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let anim = scene.world.animator_mut(id);
            Ok(anim.map(|mut a| a.warp_targets.set(target)).is_some())
        }),
    )?;
    put(
        table,
        "ClearWarpTarget",
        lua.create_function(move |lua, (id, name): (EntityArg, String)| {
            let id = id.live("Animator", "ClearWarpTarget")?;
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let anim = scene.world.animator_mut(id);
            Ok(anim.map(|mut a| a.warp_targets.clear(&name)).is_some())
        }),
    )
}
