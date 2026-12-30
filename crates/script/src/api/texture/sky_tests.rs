use mlua::Lua;

fn lua(path: &std::path::Path) -> Lua {
    let lua = Lua::new();
    crate::api::texture::register(&lua).unwrap();
    lua.globals().set("OUT", path.to_str().unwrap()).unwrap();
    lua
}

/// The smallest a script may ask for: one bake, read every way.
#[test]
fn the_smallest_sky_bakes_and_returns_plain_values() {
    let path = rusty_test_support::temp::dir().join("sky.hdr");
    let script = r#"
        local sky = Texture.BakeSky({ size = {1440, 720}, latitude = -33.9,
            datetime = "2026-06-21T12:00:00+10:00", longitude = 151.2, haze = 2, seed = 4,
            weather = "storm", clouds = 0, cloud_type = { cirrus = 1 },
            stars = 100, light_pollution = 0.5, moon_disc = false, gain = 2 }, OUT)
        assert(sky.light == "sun" and sky.path == OUT and sky.gain == 2)
        for _, body in ipairs({ sky.sun, sky.moon }) do
            assert(#body.toward == 3 and #body.rotation == 3 and #body.color == 3)
            assert(type(body.intensity) == "number")
        end
        assert(#sky.horizon == 3 and sky.moon.phase >= 0 and sky.moon.phase <= 1)
        return sky.sun.toward[3], sky.sun.rotation[1], sky.sun.intensity
    "#;
    let (south, pitch, intensity): (f32, f32, f32) = lua(&path).load(script).eval().unwrap();
    assert!(
        south < -0.7,
        "from Sydney the noon sun is to the north: {south}"
    );
    assert!((-34.0..-31.0).contains(&pitch), "{pitch}");
    assert!(intensity > 2.0, "twice a winter noon's: {intensity}");
    assert_eq!(image::image_dimensions(&path).unwrap(), (1440, 720));
}

#[test]
fn a_refused_sky_writes_nothing() {
    let folder = rusty_test_support::temp::dir().join("skies");
    let lua = lua(&folder.join("sky.hdr"));
    for (options, named) in [
        ("{ size = {1438, 719} }", "1438x719"),
        ("{ size = {8194, 4097} }", "8194x4097"),
        ("{ size = {2048, 2048} }", "2048x2048"),
        ("{ weather = 'sunny' }", "sunny"),
        ("{ clouds = 1.5 }", "clouds"),
        ("{ cloud_type = 'nimbus' }", "cloud_type"),
        ("{ cloud_darkness = -1 }", "cloud_darkness"),
        ("{ stars = 100001 }", "stars"),
        ("{ light_pollution = 2 }", "light_pollution"),
        ("{ gain = 0 }", "gain"),
        ("{ datetime = '2026-06-21T12:00:00' }", "datetime"),
    ] {
        let call = format!("return Texture.BakeSky({options}, OUT)");
        let error = lua.load(call).exec().unwrap_err().to_string();
        assert!(
            error.contains("Texture.BakeSky") && error.contains(named),
            "{error}"
        );
        if named.contains('x') {
            assert!(error.contains("1440x720 to 8192x4096"), "{error}");
        }
    }
    assert!(!folder.exists());
}
