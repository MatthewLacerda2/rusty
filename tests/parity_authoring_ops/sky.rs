//! The procedural sky's settings: `Lighting.{Get,Set}Sky*Color` and
//! `Lighting.{Get,Set}Cloud*`, the panorama's `Lighting.{Get,Set}Skybox*`, vs
//! `authoring::environment`.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use mlua::Lua;
use rusty::edit::authoring::environment as env_ops;
use rusty::scene::Scene;
use rusty::script::api::bind;

type Read = (Option<f32>, f32, f32, bool, f32);

#[test]
fn sky_api_and_shared_op_converge() -> Result<(), Box<dyn std::error::Error>> {
    let lua_scene = Rc::new(RefCell::new(Scene::new()));
    let lua = Lua::new();
    let read: Read = crate::lua::attempt(|| {
        rusty::script::api::lighting::register(&lua, bind(&lua, &lua_scene)).unwrap();
        lua.load(
            r#"
            local unset = Lighting.GetSkyZenithColor()
            Lighting.SetSkyZenithColor(-1, 0.4, 0.9)
            Lighting.SetSkyZenithColor(0 / 0, 1, 1) -- NaN: refused whole
            Lighting.SetSkyHorizonColor(1, 0.8, 0.6)
            Lighting.SetSkyGroundColor(0.2, 0.2, 0.2)
            Lighting.SetSkyGroundColor() -- follows the zenith again
            Lighting.SetCloudCoverage(3)
            Lighting.SetCloudOpacity(0.25)
            Lighting.SetCloudOpacity(math.huge) -- refused
            local _, g, _ = Lighting.GetSkyZenithColor()
            local partial = pcall(Lighting.SetSkyHorizonColor, 1, 2)
            return unset, g, Lighting.GetCloudCoverage(), partial,
                Lighting.GetCloudOpacity()
        "#,
        )
        .eval()
    })?;

    let mut op_scene = Scene::new();
    let sky = &mut op_scene.sky;
    env_ops::set_sky_zenith(sky, Some(Vec3::new(-1.0, 0.4, 0.9)));
    env_ops::set_sky_zenith(sky, Some(Vec3::new(f32::NAN, 1.0, 1.0)));
    env_ops::set_sky_horizon(sky, Some(Vec3::new(1.0, 0.8, 0.6)));
    env_ops::set_sky_ground(sky, Some(Vec3::splat(0.2)));
    env_ops::set_sky_ground(sky, None);
    env_ops::set_cloud_coverage(sky, 3.0);
    env_ops::set_cloud_opacity(sky, 0.25);
    env_ops::set_cloud_opacity(sky, f32::INFINITY);

    let lua_sky = lua_scene.borrow().sky;
    assert_eq!(lua_sky, op_scene.sky);
    assert_eq!(lua_sky.zenith, Some(Vec3::new(0.0, 0.4, 0.9)));
    assert_eq!(lua_sky.ground, None);
    assert_eq!(
        read,
        (None, 0.4, 1.0, false, 0.25),
        "a partial colour errors"
    );
    Ok(())
}

#[test]
fn skybox_look_api_and_shared_op_converge() -> Result<(), Box<dyn std::error::Error>> {
    let lua_scene = Rc::new(RefCell::new(Scene::new()));
    let lua = Lua::new();
    let read: (f32, f32, f32) = crate::lua::attempt(|| {
        rusty::script::api::lighting::register(&lua, bind(&lua, &lua_scene)).unwrap();
        lua.load(
            r#"
            Lighting.SetSkyboxExposure(2.5)
            Lighting.SetSkyboxExposure(math.huge) -- refused
            Lighting.SetSkyboxRotation(-90) -- wraps
            Lighting.SetSkyboxTint(-1, 0.5, 2)
            Lighting.SetSkyboxTint(0 / 0, 1, 1) -- NaN: refused whole
            local _, g, _ = Lighting.GetSkyboxTint()
            return Lighting.GetSkyboxExposure(), Lighting.GetSkyboxRotation(), g
        "#,
        )
        .eval()
    })?;

    let mut op_scene = Scene::new();
    let skybox = &mut op_scene.skybox;
    env_ops::set_skybox_exposure(skybox, 2.5);
    env_ops::set_skybox_exposure(skybox, f32::INFINITY);
    env_ops::set_skybox_rotation(skybox, -90.0);
    env_ops::set_skybox_tint(skybox, Vec3::new(-1.0, 0.5, 2.0));
    env_ops::set_skybox_tint(skybox, Vec3::new(f32::NAN, 1.0, 1.0));

    let lua_skybox = lua_scene.borrow().skybox;
    assert_eq!(lua_skybox, op_scene.skybox);
    assert_eq!(lua_skybox.tint, Vec3::new(0.0, 0.5, 2.0));
    assert_eq!(read, (2.5, 270.0, 0.5));
    Ok(())
}

/// The table a bake returns, as Lua holds it and as JSON.
const BAKED: &str = r#"{"path":"assets/dusk.hdr","light":"sun","gain":1,"horizon":[0.1,0.2,0.3],
    "sun":{"toward":[0,0.5,-0.8660254],"rotation":[-30,180,0],"color":[1,0.5,0.25],"intensity":0.8},
    "moon":{"toward":[0,-1,0],"rotation":[0,0,0],"color":[1,1,1],"intensity":0,"phase":0.4}}"#;

#[test]
fn a_baked_sky_applies_from_lua_with_its_light_named_or_not() {
    let lua_scene = Rc::new(RefCell::new(Scene::new()));
    let sun = lua_scene.borrow_mut().add_entity("Sun".into());
    let light = rusty::components::LightComponent {
        light_type: rusty::components::LightType::Directional,
        ..rusty::edit::authoring::default_light()
    };
    lua_scene.borrow_mut().world.set_light(sun, Some(light));
    let lua = Lua::new();
    rusty::script::api::lighting::register(&lua, bind(&lua, &lua_scene)).unwrap();
    lua.globals().set("SKY", BAKED).unwrap();
    lua.globals().set("SUN", sun).unwrap();
    for call in [
        "Lighting.ApplySky(SKY)",
        "Lighting.ApplySky(SKY, SUN)",
        r#"Lighting.ApplySky({ path = "assets/dusk.hdr", light = "sun", horizon = {0, 0, 0},
            sun = { toward = {0, 0.5, -0.8660254}, rotation = {-30, 180, 0},
                color = {1, 0.5, 0.25}, intensity = 0.8 },
            moon = { toward = {0, -1, 0}, rotation = {0, 0, 0}, color = {1, 1, 1},
                intensity = 0, phase = 0 } }, SUN)"#,
    ] {
        let mut scene = lua_scene.borrow_mut();
        scene.skybox_path.clear();
        scene.world.light_mut(sun).unwrap().intensity = 1.0;
        drop(scene);
        lua.load(call).exec().unwrap();
        let scene = lua_scene.borrow();
        assert_eq!(scene.skybox_path, "assets/dusk.hdr", "{call}");
        assert_eq!(scene.world.light(sun).unwrap().intensity, 0.8, "{call}");
        let down = scene.world.transform_direction(sun, Vec3::NEG_Z);
        assert!(down.abs_diff_eq(Vec3::new(0.0, -0.5, 0.866_025_4), 1e-5));
    }
    let error = lua.load("Lighting.ApplySky(SKY, nil)").exec().unwrap_err();
    let missed = "Lighting.ApplySky: no entity (nil id)";
    assert!(error.to_string().contains(missed), "{error}");
    for bad in ["{}", "nil", "SKY, 9999", r#"{ path = "x" }"#] {
        let call = format!("Lighting.ApplySky({bad})");
        let error = lua.load(call).exec().unwrap_err().to_string();
        assert!(error.contains("Lighting.ApplySky"), "{error}");
    }
}
