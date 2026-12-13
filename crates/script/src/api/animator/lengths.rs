use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_scene::Scene;

/// `SetBoneLength` / `GetBoneLength`: a bone's length factor, per character.
pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetBoneLength",
        lua.create_function(move |lua, (id, bone, factor): (EntityArg, String, f32)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Animator", "SetBoneLength")?;
            let set = scene.borrow_mut().set_bone_length(id, &bone, factor);
            set.map_err(|e| mlua::Error::RuntimeError(format!("Animator.SetBoneLength: {e}")))
        }),
    )?;
    put(
        table,
        "GetBoneLength",
        lua.create_function(move |lua, (id, bone): (EntityArg, String)| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene
                .world
                .animator(id.read())
                .map(|a| a.bone_lengths.get(&bone)))
        }),
    )
}
