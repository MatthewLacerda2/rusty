//! A realtime probe's fields and Unity's `RenderProbe` / `IsFinishedRendering`.

use mlua::Table;

use super::super::{put, Reg};
use crate::api::ApiCell;
use rusty_scene::lighting::reflection_probe::listed;
use rusty_scene::{ProbeMode, ReflectionProbe, RefreshMode, Scene, TimeSlicing};

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "Render",
        lua.create_function(move |lua, index: u32| {
            let scene = scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene.reflection_probes.request_render(index as usize))
        }),
    )?;
    put(
        table,
        "IsFinishedRendering",
        lua.create_function(move |lua, render: u32| {
            let scene = scene.get(lua)?;
            let finished = scene.borrow().reflection_probes.renders.is_finished(render);
            Ok(finished)
        }),
    )
}

pub(super) fn read_modes(t: &Table, p: &ReflectionProbe) -> mlua::Result<()> {
    t.set("mode", format!("{:?}", p.mode))?;
    t.set("refreshMode", format!("{:?}", p.refresh_mode))?;
    t.set("timeSlicing", format!("{:?}", p.time_slicing))?;
    t.set("fadeTime", p.fade_time)
}

/// Names are case-insensitive; an unknown one errors with the list.
pub(super) fn write_modes(p: &mut ReflectionProbe, t: &Table) -> mlua::Result<()> {
    if let Some(v) = t.get::<Option<String>>("mode")? {
        let all = listed(&ProbeMode::ALL);
        let bad = || mlua::Error::runtime(format!("mode {v:?}: {all}"));
        p.mode = ProbeMode::named(&v).ok_or_else(bad)?;
    }
    if let Some(v) = t.get::<Option<String>>("refreshMode")? {
        let all = listed(&RefreshMode::ALL);
        let bad = || mlua::Error::runtime(format!("refreshMode {v:?}: {all}"));
        p.refresh_mode = RefreshMode::named(&v).ok_or_else(bad)?;
    }
    if let Some(v) = t.get::<Option<String>>("timeSlicing")? {
        let all = listed(&TimeSlicing::ALL);
        let bad = || mlua::Error::runtime(format!("timeSlicing {v:?}: {all}"));
        p.time_slicing = TimeSlicing::named(&v).ok_or_else(bad)?;
    }
    if let Some(v) = t.get::<Option<f32>>("fadeTime")? {
        p.fade_time = v;
    }
    Ok(())
}
