//! `Lighting.SetSkybox(path, { fade = … })` in Play, headless: what a script asks for, and all that
//! ends a fade.

use rusty_core::paths;
use rusty_scene::Scene;
use rusty_test_support::panorama::fixture;

use super::fixture::world_at;
use super::GameWorld;

const DT: f32 = 0.25;

fn sky(name: &str) -> String {
    paths::to_slash(std::path::Path::new(&fixture(name, [200; 3], [90; 3], 0)))
}

/// A scene under sky `<tag>_a.png`, playing.
fn playing(tag: &str) -> (GameWorld, String) {
    let mut scene = Scene::new();
    scene.skybox_path = sky(&format!("{tag}_a.png"));
    let path = rusty_test_support::temp::dir().join(format!("{tag}.scene"));
    let path = paths::to_slash(&path);
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let mut gw = world_at(&path).0;
    gw.set_playing(true);
    gw.tick(DT);
    (gw, path)
}

fn eval(gw: &GameWorld, code: &str) -> String {
    gw.script_manager().eval(code).unwrap()
}

/// Each sky drawn, by its file's last letter, and its weight.
fn drawn(gw: &GameWorld) -> Vec<(char, f32)> {
    let skies = gw.scene().borrow().drawn_skies().into_iter();
    let letter = |p: &str| p.trim_end_matches(".png").chars().last().unwrap_or('-');
    skies.map(|(s, w)| (letter(&s.path), w)).collect()
}

/// A second of fading from `a` to `b`, a quarter of it gone.
fn fading(tag: &str) -> (GameWorld, String, String) {
    let (mut gw, path) = playing(tag);
    let b = sky(&format!("{tag}_b.png"));
    eval(&gw, &format!("Lighting.SetSkybox('{b}', {{ fade = 1 }})"));
    gw.tick(DT);
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('a', 0.75), ('b', 0.25)]);
    (gw, path, b)
}

#[test]
fn a_fade_begins_on_the_tick_of_its_call_and_runs_on_game_time() {
    let (mut gw, _) = playing("clock");
    let b = sky("clock_b.png");
    eval(&gw, &format!("Lighting.SetSkybox('{b}', {{ fade = 1 }})"));
    assert_eq!(eval(&gw, "return Lighting.GetSkybox()"), b);
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('a', 1.0), ('b', 0.0)], "read on this tick");
    eval(&gw, "Time.SetTimeScale(0.5)");
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('a', 0.875), ('b', 0.125)]);
    eval(&gw, "Time.SetTimeScale(1)");
    for _ in 0..4 {
        gw.tick(DT);
    }
    assert_eq!(drawn(&gw), [('b', 1.0)]);
    assert!(!gw.scene().borrow().sky_fades());
}

#[test]
fn a_call_with_no_fade_cuts() {
    for (i, opts) in ["", ", {}", ", { fade = 0 }"].iter().enumerate() {
        let (gw, _, b) = fading(&format!("cut{i}"));
        eval(&gw, &format!("Lighting.SetSkybox('{b}'{opts})"));
        assert_eq!(drawn(&gw), [('b', 1.0)], "{opts:?}, the same path");
        let c = sky(&format!("cut{i}_c.png"));
        eval(&gw, &format!("Lighting.SetSkybox('{c}'{opts})"));
        assert_eq!(drawn(&gw), [('c', 1.0)], "{opts:?}");
    }
}

#[test]
fn a_missing_or_broken_file_keeps_the_old_sky_and_says_so_once() {
    let broken = rusty_test_support::temp::dir().join("broken_x.png");
    std::fs::write(&broken, b"\x89PNG\r\n\x1a\ncut").unwrap();
    for (tag, file) in [
        ("gone", "no/such.png".into()),
        ("bad", paths::to_slash(&broken)),
    ] {
        let (mut gw, _) = playing(tag);
        rusty_test_support::logs::init();
        rusty_test_support::logs::take();
        eval(
            &gw,
            &format!("Lighting.SetSkybox('{file}', {{ fade = 1 }})"),
        );
        for _ in 0..8 {
            gw.tick(DT);
        }
        assert_eq!(drawn(&gw), [('a', 1.0)], "{file}");
        let said = rusty_test_support::logs::take();
        let said = said.iter().filter(|l| l.contains("could not be read"));
        assert_eq!(said.count(), 1, "{file}");
    }
}

#[test]
fn a_load_additive_or_not_ends_the_fade_on_the_scenes_own_sky() {
    let (mut gw, path, _) = fading("load");
    eval(&gw, &format!("Scene.Load('{path}')"));
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('a', 1.0)], "the loaded scene's");
    let (mut gw, _, _) = fading("join");
    eval(&gw, &format!("Scene.Load('{path}', 'Additive')"));
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('b', 1.0)], "the active scene's");
}

#[test]
fn stop_puts_the_authored_sky_back_and_play_begins_with_no_fade() {
    let (mut gw, _, b) = fading("stop");
    gw.set_playing(false);
    gw.tick(DT);
    assert_eq!(drawn(&gw), [('a', 1.0)]);
    rusty_edit::authoring::environment::fade_skybox(&mut gw.scene().borrow_mut(), &b, 1.0);
    assert_eq!(drawn(&gw), [('b', 1.0)], "edit mode runs no tick: a cut");
    gw.scene().borrow_mut().begin_sky_fade("", 1.0);
    gw.set_playing(true);
    gw.tick(DT);
    assert!(!gw.scene().borrow().sky_fades());
}

#[test]
fn a_fade_that_is_no_length_of_time_is_refused_and_changes_nothing() {
    let (gw, _) = playing("refused");
    let cases = [
        ("fade = 0/0", "fade must be a finite number"),
        ("fade = -1", "fade must be a finite number"),
        ("fade = math.huge", "fade must be a finite number"),
        ("fade = 'slow'", "fade must be a number"),
        ("fad = 1", "unknown option \"fad\""),
    ];
    for (opts, why) in cases {
        let code = format!("Lighting.SetSkybox('x_z.png', {{ {opts} }})");
        let err = gw.script_manager().eval(&code).unwrap_err().to_string();
        assert!(err.contains(why), "{opts}: {err}");
        assert_eq!(drawn(&gw), [('a', 1.0)], "{opts}");
    }
}
