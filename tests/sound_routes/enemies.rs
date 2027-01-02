//! A perceiver that hears by `"Paths"` in a baked level, in Play.

use super::*;
use crate::lifecycle::Matrix;
use rusty::dev::demo::state_digest;

/// A bot in the radio's room, its ear where the radio is; the gun is the camera's.
const BOT: &str = "local bot = Scene.CreateEntity('Bot')
    Transform.SetPosition(bot, 9, 0, 5) Scene.AddComponent(bot, 'AIPerception')
    AIPerception.SetEyeHeight(bot, 1.5) AIPerception.SetHearingMode(bot, 'Paths')
    AIPerception.SetHearingRange(bot, 20)
    Transform.SetPosition(Scene.CreateEntity('Gun'), 1, 1.5, 5)\n";

const SHOOT: &str = "local gun = Scene.FindEntityByName('Gun')
    local x, y, z = Transform.GetPosition(gun)
    AIPerception.ReportNoise(x, y, z, 1, { instigator = gun, tag = 'shot' })\n";

/// What the bot knows of the gun: where it was, and the opening it was heard by.
const KNOWS: &str = "local k = AIPerception.Get(Scene.FindEntityByName('Bot'),
        Scene.FindEntityByName('Gun'))
    if not k then return 'nothing' end
    local gx = Transform.GetPosition(Scene.FindEntityByName('Gun'))
    local via = k.via and string.format('%.0f %.0f', k.via.x - gx, k.via.z - k.z) or 'no door'
    return string.format('%.0f by %s', k.x - gx, via)";

pub(super) fn level() -> String {
    rooms(0.0, "Radio") + CAMERA + DOOR + BOT
}

pub(super) fn shot(s: &mut Session) -> String {
    s.eval("AIPerception.Forget(Scene.FindEntityByName('Bot'))")
        .unwrap();
    s.eval(SHOOT).unwrap();
    step(s, 1);
    s.eval(KNOWS).unwrap()
}

pub(super) fn set_door(s: &Session, open: bool) {
    let line = format!("AudioPortal.SetOpen(Scene.FindEntityByName('Door'), {open})");
    s.eval(&line).unwrap();
}

#[test]
fn a_shot_in_the_next_room_is_heard_by_the_doorway_the_tick_it_is_made() {
    let mut s = play(&level(), "enemy");
    step(&mut s, 1);
    assert_eq!(shot(&mut s), "0 by 4 -2");
    set_door(&s, false);
    assert_eq!(shot(&mut s), "nothing", "8 m through the wall sound as 46");
    let reach = |s: &Session, m: u32| {
        let line = format!("AIPerception.SetHearingRange(Scene.FindEntityByName('Bot'), {m})");
        s.eval(&line).unwrap();
    };
    reach(&s, 45);
    assert_eq!(shot(&mut s), "nothing");
    reach(&s, 47);
    assert_eq!(shot(&mut s), "0 by no door");
    set_door(&s, true);
    assert_eq!(shot(&mut s), "0 by 4 -2");
}

/// The state and what the bot knows, over a door that shuts and opens and a gun that walks.
fn trace(mode: &str) -> Vec<(String, String)> {
    let mut s = play(&level(), &format!("enemy_{mode}"));
    s.eval(&format!("Audio.SetPropagation('{mode}')")).unwrap();
    let tick = |k: usize| {
        set_door(&s, !(15..25).contains(&k));
        let x = 1.0 + k as f32 * 0.05;
        let walk = format!("Transform.SetPosition(Scene.FindEntityByName('Gun'), {x}, 1.5, 5)");
        s.eval(&format!("{walk}\n{SHOOT}")).unwrap();
        step(&mut s, 1);
        (state_digest(s.world()), s.eval(KNOWS).unwrap())
    };
    (0..40).map(tick).collect()
}

#[test]
fn the_audio_setting_moves_no_bit_of_what_enemies_hear() {
    let paths = trace("Paths");
    assert!(paths.iter().any(|t| t.1.contains("by 3 ")), "{paths:?}");
    for mode in ["Off", "Simple"] {
        assert_eq!(trace(mode), paths, "{mode}");
    }
}

#[test]
fn a_shot_is_heard_by_its_doorway_through_every_event() {
    Matrix::new(|cell| {
        cell.run(&level()).unwrap();
        let path = cell.dir().join("main.scene");
        let path = path.to_string_lossy();
        cell.run(&format!("Scene.Save('{path}') Audio.BakePaths()"))
            .unwrap();
    })
    .during_play(|cell| {
        // The World may shift under the one that waits.
        cell.run(SHOOT)?;
        cell.run("Time.Step(2)")?;
        match cell.eval(KNOWS)?.as_str() {
            "0 by 4 -2" => cell.run(SHOOT).map(drop),
            other => Err(format!("knows {other}")),
        }
    })
    .check("nothing is known of the last run", |cell| {
        match cell.eval(KNOWS)?.as_str() {
            "nothing" => Ok(()),
            other => Err(format!("knows {other}")),
        }
    })
    .holds();
}

fn waits(s: &Session) -> bool {
    !s.world().script_manager().noises_cell().borrow().is_empty()
}

#[test]
fn stop_and_a_single_load_drop_the_noises_that_wait() {
    let mut s = Session::new("").unwrap();
    s.eval(&level()).unwrap();
    let path = save(&s, "enemy_load");
    // After the tick's hearing, so the shot is left for the next one.
    let late = format!(
        "return {{ LateUpdate = function()
            if not LATE then return end
            {SHOOT}
            if LATE == 'load' then Scene.Load('{path}') end
            LATE = nil
        end }}"
    );
    let bot = s.world().scene().borrow().find_entity_by_name("Bot");
    let scene = s.world().scene().clone();
    crate::play::attach_script(&mut scene.borrow_mut(), bot.unwrap(), "late.lua", &late);
    s.command("Time.Pause()").unwrap();
    for (late, left) in [("'load'", false), ("'stop'", true)] {
        s.command("Editor.EnterPlay()").unwrap();
        step(&mut s, 1);
        s.eval(&format!("LATE = {late}")).unwrap();
        step(&mut s, 1);
        assert_eq!(waits(&s), left, "{late}");
        let before = state_digest(s.world());
        s.eval(SHOOT).unwrap();
        assert_ne!(state_digest(s.world()), before, "one more waits");
        s.command("Editor.ExitPlay()").unwrap();
        assert!(!waits(&s));
    }
}
