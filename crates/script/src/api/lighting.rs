use glam::Vec3;
use mlua::{Lua, Variadic};

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::lua_json::{decode, recipe_json};
use crate::api::ApiCell;
use rusty_edit::authoring::environment as env_ops;
use rusty_edit::authoring::sky::apply_sky;
use rusty_scene::Scene;

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let table = lua.create_table().map_err(|e| e.to_string())?;
    register_skybox(lua, &table, scene)?;
    register_skybox_look(lua, &table, scene)?;
    register_ambient(lua, &table, scene)?;
    register_ambient_gradient(lua, &table, scene)?;
    register_sky_colors(lua, &table, scene)?;
    register_clouds(lua, &table, scene)?;
    register_apply_sky(lua, &table, scene)?;
    lua.globals()
        .set("Lighting", table)
        .map_err(|e| e.to_string())
}

fn register_skybox(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "GetSkybox",
        lua.create_function(move |lua, ()| Ok(scene.get(lua)?.borrow().skybox_path.clone())),
    )?;
    put(
        table,
        "SetSkybox",
        lua.create_function(
            move |lua, (path, opts): (Option<String>, Option<mlua::Table>)| {
                let seconds = opts.map_or(Ok(0.0), |o| fade_seconds(&o))?;
                let path = path.as_deref().unwrap_or("");
                let scene = scene.get(lua)?;
                let scene = &mut scene.borrow_mut();
                match seconds > 0.0 {
                    true => env_ops::fade_skybox(scene, path, seconds),
                    false => env_ops::set_skybox(scene, path),
                }
                Ok(())
            },
        ),
    )
}

fn fade_seconds(opts: &mlua::Table) -> mlua::Result<f32> {
    let refused = |why: String| mlua::Error::runtime(format!("Lighting.SetSkybox: {why}"));
    for pair in opts.pairs::<mlua::Value, mlua::Value>() {
        let key = pair?.0.to_string()?;
        if key != "fade" {
            return Err(refused(format!(
                "unknown option {key:?}; expected \"fade\""
            )));
        }
    }
    let fade = opts.get::<Option<f32>>("fade");
    let fade = fade.map_err(|_| refused("fade must be a number of seconds".into()))?;
    match fade.unwrap_or(0.0) {
        s if s.is_finite() && s >= 0.0 => Ok(s),
        s => Err(refused(format!(
            "fade must be a finite number of seconds, 0 or more, not {s}"
        ))),
    }
}

/// Unity's *Skybox/Panoramic* `_Exposure`, `_Rotation` and `_Tint`.
fn register_skybox_look(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    use rusty_scene::SkyboxSettings;
    type Read = fn(&SkyboxSettings) -> f32;
    type Write = fn(&mut SkyboxSettings, f32);
    let knobs: [(&str, Read, Write); 2] = [
        ("Exposure", |s| s.exposure, env_ops::set_skybox_exposure),
        ("Rotation", |s| s.rotation, env_ops::set_skybox_rotation),
    ];
    for (name, read, write) in knobs {
        put(
            table,
            &format!("GetSkybox{name}"),
            lua.create_function(move |lua, ()| Ok(read(&scene.get(lua)?.borrow().skybox))),
        )?;
        put(
            table,
            &format!("SetSkybox{name}"),
            lua.create_function(move |lua, v: f32| {
                write(&mut scene.get(lua)?.borrow_mut().skybox, v);
                Ok(())
            }),
        )?;
    }
    put(
        table,
        "GetSkyboxTint",
        lua.create_function(move |lua, ()| {
            let c = scene.get(lua)?.borrow().skybox.tint;
            Ok((c.x, c.y, c.z))
        }),
    )?;
    put(
        table,
        "SetSkyboxTint",
        lua.create_function(move |lua, (r, g, b): (f32, f32, f32)| {
            let tint = Vec3::new(r, g, b);
            env_ops::set_skybox_tint(&mut scene.get(lua)?.borrow_mut().skybox, tint);
            Ok(())
        }),
    )
}

fn register_ambient(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "GetAmbientColor",
        lua.create_function(move |lua, ()| {
            let c = scene.get(lua)?.borrow().ambient_color;
            Ok((c.x, c.y, c.z))
        }),
    )?;
    put(
        table,
        "SetAmbientColor",
        lua.create_function(move |lua, (r, g, b): (f32, f32, f32)| {
            env_ops::set_ambient_color(&mut scene.get(lua)?.borrow_mut(), Vec3::new(r, g, b));
            Ok(())
        }),
    )?;
    put(
        table,
        "GetAmbientIntensity",
        lua.create_function(move |lua, ()| Ok(scene.get(lua)?.borrow().ambient_intensity)),
    )?;
    put(
        table,
        "SetAmbientIntensity",
        lua.create_function(move |lua, v: f32| {
            env_ops::set_ambient_intensity(&mut scene.get(lua)?.borrow_mut(), v);
            Ok(())
        }),
    )
}

/// `{Get,Set}AmbientMode` (`"Color"`, `"Gradient"` or `"Skybox"`) and
/// `{Get,Set}Ambient{Sky,Equator,Ground}Color` (`r, g, b`): Unity's
/// `RenderSettings.ambientMode` and its trilight colours.
fn register_ambient_gradient(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    use rusty_scene::{AmbientMode, AmbientSettings};
    put(
        table,
        "GetAmbientMode",
        lua.create_function(move |lua, ()| Ok(scene.get(lua)?.borrow().ambient.mode.name())),
    )?;
    put(
        table,
        "SetAmbientMode",
        lua.create_function(move |lua, name: String| { let scene = &*scene.get(lua)?;
            let mode = AmbientMode::from_name(&name).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "Lighting.SetAmbientMode: unknown mode {name:?} (\"Color\", \"Gradient\" or \"Skybox\")"
                ))
            })?;
            env_ops::set_ambient_mode(&mut scene.borrow_mut().ambient, mode);
            Ok(())
        }),
    )?;
    type Read = fn(&AmbientSettings) -> Vec3;
    type Write = fn(&mut AmbientSettings, Vec3);
    let colors: [(&str, Read, Write); 3] = [
        ("Sky", |a| a.sky, env_ops::set_ambient_sky_color),
        ("Equator", |a| a.equator, env_ops::set_ambient_equator_color),
        ("Ground", |a| a.ground, env_ops::set_ambient_ground_color),
    ];
    for (name, read, write) in colors {
        put(
            table,
            &format!("GetAmbient{name}Color"),
            lua.create_function(move |lua, ()| {
                let c = read(&scene.get(lua)?.borrow().ambient);
                Ok((c.x, c.y, c.z))
            }),
        )?;
        put(
            table,
            &format!("SetAmbient{name}Color"),
            lua.create_function(move |lua, (r, g, b): (f32, f32, f32)| {
                write(
                    &mut scene.get(lua)?.borrow_mut().ambient,
                    Vec3::new(r, g, b),
                );
                Ok(())
            }),
        )?;
    }
    Ok(())
}

type SkyColorOp = fn(&mut rusty_scene::SkySettings, Option<Vec3>);

fn register_sky_colors(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    type Read = fn(&rusty_scene::SkySettings) -> Option<Vec3>;
    let colors: [(&str, Read, SkyColorOp); 3] = [
        ("Zenith", |s| s.zenith, env_ops::set_sky_zenith),
        ("Horizon", |s| s.horizon, env_ops::set_sky_horizon),
        ("Ground", |s| s.ground, env_ops::set_sky_ground),
    ];
    for (name, read, write) in colors {
        put(
            table,
            &format!("GetSky{name}Color"),
            lua.create_function(move |lua, ()| {
                let c = read(&scene.get(lua)?.borrow().sky);
                Ok((c.map(|c| c.x), c.map(|c| c.y), c.map(|c| c.z)))
            }),
        )?;
        put(
            table,
            &format!("SetSky{name}Color"),
            lua.create_function(move |lua, rgb: (Option<f32>, Option<f32>, Option<f32>)| {
                let color = match rgb {
                    (Some(r), Some(g), Some(b)) => Some(Vec3::new(r, g, b)),
                    (None, None, None) => None,
                    _ => {
                        return Err(mlua::Error::runtime(format!(
                            "Lighting.SetSky{name}Color: give r, g, b, or nothing to follow"
                        )))
                    }
                };
                write(&mut scene.get(lua)?.borrow_mut().sky, color);
                Ok(())
            }),
        )?;
    }
    Ok(())
}

fn register_clouds(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    type Read = fn(&rusty_scene::SkySettings) -> f32;
    type Write = fn(&mut rusty_scene::SkySettings, f32);
    let knobs: [(&str, Read, Write); 2] = [
        (
            "Coverage",
            |s| s.cloud_coverage,
            env_ops::set_cloud_coverage,
        ),
        ("Opacity", |s| s.cloud_opacity, env_ops::set_cloud_opacity),
    ];
    for (name, read, write) in knobs {
        put(
            table,
            &format!("GetCloud{name}"),
            lua.create_function(move |lua, ()| Ok(read(&scene.get(lua)?.borrow().sky))),
        )?;
        put(
            table,
            &format!("SetCloud{name}"),
            lua.create_function(move |lua, v: f32| {
                write(&mut scene.get(lua)?.borrow_mut().sky, v);
                Ok(())
            }),
        )?;
    }
    Ok(())
}

fn register_apply_sky(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "ApplySky",
        lua.create_function(
            move |lua, (sky, light): (mlua::Value, Variadic<EntityArg>)| {
                let failed = |e| mlua::Error::RuntimeError(format!("Lighting.ApplySky: {e}"));
                let sky = recipe_json(&sky).and_then(decode).map_err(failed)?;
                let light = light.first().map(|l| l.live("Lighting", "ApplySky"));
                let light = light.transpose()?;
                let scene = scene.get(lua)?;
                let applied = apply_sky(&mut scene.borrow_mut(), &sky, light).map_err(failed)?;
                if applied.is_none() {
                    log::warn!(
                    "[Lighting] ApplySky: the scene has no active directional light to be the sun"
                );
                }
                Ok(())
            },
        ),
    )
}
