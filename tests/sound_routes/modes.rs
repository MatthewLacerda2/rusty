//! Who sets how sound travels, through the API: the game, the level, Play.

use super::*;

/// The mode in force and who set it.
fn said(s: &Session) -> String {
    s.eval("local mode, who = Audio.GetPropagation() return mode .. ' ' .. who")
        .unwrap()
}

/// A level with no walls and no bake, saved with `level`'s own mode.
fn level(s: &Session, name: &str, level: &str) -> String {
    let path = crate::temp::dir().join(format!("modes_{name}.scene"));
    let path = path.to_string_lossy().into_owned();
    let line = format!("Scene.New() Audio.SetScenePropagation({level}) Scene.Save('{path}')");
    s.eval(&line).unwrap();
    path
}

#[test]
fn the_game_then_the_level_then_play_says_how_sound_travels() {
    let mut s = Session::new("").expect("an empty session boots");
    let plain = level(&s, "plain", "nil");
    let deaf = level(&s, "deaf", "'Off'");
    s.eval(&format!("Scene.Load('{plain}')")).unwrap();
    s.command("Time.Pause()").unwrap();
    assert_eq!(said(&s), "Simple Game");
    s.eval("Audio.SetDefaultPropagation('off')").unwrap();
    assert_eq!(said(&s), "Simple Game", "applied at the next Play or Stop");
    s.command("Editor.EnterPlay()").unwrap();
    assert_eq!(said(&s), "Off Game");

    s.command(&format!("Scene.Load('{deaf}', 'Additive')"))
        .unwrap();
    step(&mut s, 1);
    assert_eq!(said(&s), "Off Game", "only the active scene's holds");
    s.eval("Audio.SetScenePropagation('Simple')").unwrap();
    assert_eq!(said(&s), "Simple Level");
    s.eval(&format!("Scene.SetActiveScene('{deaf}')")).unwrap();
    step(&mut s, 1);
    assert_eq!(said(&s), "Off Level", "the scene now active");

    s.eval("Audio.SetPropagation('Simple')").unwrap();
    assert_eq!(said(&s), "Simple Play");
    s.eval(&format!("Scene.Load('{deaf}')")).unwrap();
    step(&mut s, 1);
    assert_eq!(said(&s), "Simple Play", "a load keeps Play's");
    s.command("Editor.ExitPlay()").unwrap();
    assert_eq!(
        said(&s),
        "Off Game",
        "the edited scene, with none of its own, restored"
    );
    s.eval(&format!("Scene.Load('{deaf}')")).unwrap();
    assert_eq!(said(&s), "Off Level", "a saved scene keeps its mode");
    let own = s.eval("return Audio.GetScenePropagation()").unwrap();
    assert_eq!(own, "Off");
}

#[test]
fn paths_with_no_bake_plays_simple_and_a_bad_name_is_refused() {
    let s = Session::new("").unwrap();
    s.eval("Audio.SetPropagation('Paths')").unwrap();
    assert_eq!(said(&s), "Simple Play");
    for call in [
        "SetPropagation",
        "SetScenePropagation",
        "SetDefaultPropagation",
    ] {
        let err = s.eval(&format!("Audio.{call}('Waves')")).unwrap_err();
        assert!(err.contains("Off, Simple, Paths"), "{call}: {err}");
    }
    assert_eq!(said(&s), "Simple Play");
}

#[test]
fn the_scene_now_active_changes_what_is_heard() {
    let s = Session::new("").unwrap();
    s.eval("Audio.SetScenePropagation('Off')").unwrap();
    let deaf = save(&s, "deaf_piece");
    let mut s = play(&(rooms(0.0, "Radio") + CAMERA), "hearing");
    step(&mut s, 30);
    let [gain, _, _, share] = heard(&s, "Radio");
    assert!(share > 0.5, "the level asks for Paths: {share}");

    s.command(&format!("Scene.Load('{deaf}', 'Additive')"))
        .unwrap();
    step(&mut s, 1);
    s.eval(&format!("Scene.SetActiveScene('{deaf}')")).unwrap();
    step(&mut s, 30);
    let [open, _, metres, share] = heard(&s, "Radio");
    assert!(
        open > gain && metres == 0.0 && share == 0.0,
        "{gain} {open}"
    );
}
