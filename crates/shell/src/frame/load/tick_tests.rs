//! A play-mode `Scene.Load` in the windowed loop: the new scene's first tick ends the
//! swap's frame, the load's time is not owed, and no pose blends across it.

use super::frame_tests::playing_world;
use super::*;
use rusty_core::paths;
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_scene::{Scene, ScriptComponent};

/// A level whose one script moves `Survivor` 1 m up on `Start` (`SetPosition`).
fn write_level(tag: &str) -> String {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_2122_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let lua = paths::to_slash(&dir.join("mover.lua"));
    let code = "return { Start = function(id)\n\
        local s = Scene.FindEntityByName('Survivor')\n\
        local x, y, z = Transform.GetPosition(s)\n\
        Transform.SetPosition(s, x, y + 1, z) end }";
    std::fs::write(&lua, code).unwrap();
    let mut level = Scene::new();
    let id = level.add_entity("Mover".to_string());
    *level.world.scripts_mut(id).unwrap() = vec![ScriptComponent {
        path: lua,
        ..Default::default()
    }];
    let path = paths::to_slash(&dir.join("level.scene"));
    rusty_edit::save_to_file(&level, &path).unwrap();
    path
}

/// A world about to enter Play with one box, `Survivor`.
fn survivor() -> (GameWorld, u32) {
    let game = playing_world();
    let id = create_entity(
        &mut game.scene().borrow_mut(),
        "Survivor",
        Some(Primitive::Box),
    );
    (game, id)
}

/// A world in Play, past the entry frame, with `Survivor` marked
/// `DontDestroyOnLoad` and a load of `level` queued for the next tick.
fn loading(tag: &str) -> (GameWorld, u32, FixedTicks, DrawPoses) {
    let level = write_level(tag);
    let (mut game, id) = survivor();
    let (mut ticks, mut poses) = Default::default();
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.016);
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.016);
    for _ in 0..3 {
        advance_sim(
            &mut game,
            Step::of(&mut ticks, &mut poses),
            FIXED_DELTA_TIME,
        );
    }
    let eval = |code: String| game.script_manager().eval(&code).unwrap();
    eval(format!("Scene.DontDestroyOnLoad({id})"));
    eval(format!("Scene.Load('{level}')"));
    (game, id, ticks, poses)
}

#[test]
fn the_new_scenes_first_tick_ends_the_frame_and_the_load_is_not_owed() {
    let (mut game, _, mut ticks, mut poses) = loading("owe");
    let (before, frame) = (game.scene().borrow().id(), game.play_frame());
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.1); // six ticks owed
    assert_ne!(game.scene().borrow().id(), before, "the level loaded");
    assert_eq!(game.play_frame(), frame + 2, "the load's tick, then one");
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.3); // the load's cost
    assert_eq!(game.play_frame(), frame + 2, "the load's time is not owed");
    let mut tick = || {
        let step = Step::of(&mut ticks, &mut poses);
        advance_sim(&mut game, step, FIXED_DELTA_TIME);
        game.play_frame()
    };
    assert_eq!(tick(), frame + 2, "the lent tick is paid back");
    assert_eq!(tick(), frame + 3, "then the clock runs again");
}

#[test]
fn a_survivor_the_new_scene_moves_is_never_blended_from_its_old_pose() {
    let (mut game, id, mut ticks, mut poses) = loading("pose");
    let mut frames = vec![FIXED_DELTA_TIME; 3];
    frames.extend([0.007; 6]);
    for raw in frames {
        let y = |g: &GameWorld| g.scene().borrow().world.transform(id).unwrap().position.y;
        let before = y(&game);
        advance_sim(&mut game, Step::of(&mut ticks, &mut poses), raw);
        if y(&game) - before > 0.5 {
            // The tick that ran the level's `Start`: drawn where it landed.
            let scene = game.scene().borrow();
            let drawn = poses.world(&scene, id).w_axis.truncate();
            let live = scene.world.world_position(id);
            assert_eq!(drawn, live, "not smeared up from the outgoing scene's pose");
            return;
        }
    }
    panic!(
        "Start never moved the survivor: {:?}",
        game.console().borrow().messages
    );
}

#[test]
fn a_frame_without_a_load_still_runs_every_owed_tick() {
    let (mut game, _) = survivor();
    let (mut ticks, mut poses) = Default::default();
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.016);
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.016);
    let frame = game.play_frame();
    advance_sim(&mut game, Step::of(&mut ticks, &mut poses), 0.1);
    assert_eq!(game.play_frame(), frame + 6);
}
